use std::fmt;

use serde::{Deserialize, Deserializer};

use crate::config::{self, keyring};

#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Proxy {
    Http {
        host: String,
        port: u16,
        username: Option<String>,
        password: Option<String>,
        #[serde(default)]
        password_keyring: keyring::Password,
    },
    Socks5 {
        host: String,
        port: u16,
        username: Option<String>,
        password: Option<String>,
        #[serde(default)]
        password_keyring: keyring::Password,
    },
}

/// Reads an optional proxy. The removed `tor` proxy type is ignored with a
/// warning so older config files keep loading and connect without a proxy.
pub fn deserialize_optional<'de, D>(
    deserializer: D,
) -> Result<Option<Proxy>, D::Error>
where
    D: Deserializer<'de>,
{
    #[derive(Deserialize)]
    #[serde(rename_all = "snake_case")]
    enum Compat {
        Http {
            host: String,
            port: u16,
            username: Option<String>,
            password: Option<String>,
            #[serde(default)]
            password_keyring: keyring::Password,
        },
        Socks5 {
            host: String,
            port: u16,
            username: Option<String>,
            password: Option<String>,
            #[serde(default)]
            password_keyring: keyring::Password,
        },
        Tor,
    }

    Ok(
        match Option::<Compat>::deserialize(deserializer)? {
            None => None,
            Some(Compat::Http {
                host,
                port,
                username,
                password,
                password_keyring,
            }) => Some(Proxy::Http {
                host,
                port,
                username,
                password,
                password_keyring,
            }),
            Some(Compat::Socks5 {
                host,
                port,
                username,
                password,
                password_keyring,
            }) => Some(Proxy::Socks5 {
                host,
                port,
                username,
                password,
                password_keyring,
            }),
            Some(Compat::Tor) => {
                log::warn!(
                    "[config.toml] The tor proxy is no longer supported, ignoring it and connecting without a proxy"
                );
                None
            }
        },
    )
}

impl Proxy {
    pub async fn set_password(
        &mut self,
        default_key: impl Fn(&str) -> String,
        context: &str,
    ) -> Result<(), config::Error> {
        match self {
            Proxy::Http {
                password,
                password_keyring,
                ..
            } => {
                set_password(
                    password,
                    password_keyring,
                    default_key("http"),
                    "HTTP proxy password",
                    context,
                )
                .await
            }
            Proxy::Socks5 {
                password,
                password_keyring,
                ..
            } => {
                set_password(
                    password,
                    password_keyring,
                    default_key("socks5"),
                    "SOCKS5 proxy password",
                    context,
                )
                .await
            }
        }
    }
}

impl From<Proxy> for irc::connection::Proxy {
    fn from(proxy: Proxy) -> irc::connection::Proxy {
        match proxy {
            Proxy::Http {
                host,
                port,
                username,
                password,
                password_keyring: _,
            } => irc::connection::Proxy::Http {
                host,
                port,
                username,
                password,
            },
            Proxy::Socks5 {
                host,
                port,
                username,
                password,
                password_keyring: _,
            } => irc::connection::Proxy::Socks5 {
                host,
                port,
                username,
                password,
            },
        }
    }
}

impl fmt::Display for Proxy {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Proxy::Http { host, port, .. } => {
                write!(f, "http://{host}:{port}")
            }
            Proxy::Socks5 { host, port, .. } => {
                write!(f, "socks5://{host}:{port}")
            }
        }
    }
}

pub fn build_client(
    proxy: Option<&Proxy>,
    identity: Option<reqwest::Identity>,
) -> Result<reqwest::Client, BuildError> {
    let mut builder = match proxy {
        None => reqwest::Client::builder(),
        Some(Proxy::Http {
            host,
            port,
            username,
            password,
            password_keyring: _,
        }) => {
            let mut proxy =
                reqwest::Proxy::all(format!("http://{host}:{port}"))?;

            if let Some(username) = username
                && let Some(password) = password
            {
                proxy = proxy.basic_auth(username, password);
            }

            reqwest::Client::builder().proxy(proxy)
        }
        Some(Proxy::Socks5 {
            host,
            port,
            username,
            password,
            password_keyring: _,
        }) => {
            let mut proxy =
                reqwest::Proxy::all(format!("socks5://{host}:{port}"))?;

            if let Some(username) = username
                && let Some(password) = password
            {
                proxy = proxy.basic_auth(username, password);
            }

            reqwest::Client::builder().proxy(proxy)
        }
    };

    if let Some(identity) = identity {
        builder = builder.identity(identity);
    }

    Ok(builder.build()?)
}

#[derive(Debug, thiserror::Error)]
pub enum BuildError {
    #[error("reqwest error: {0}")]
    Reqwest(#[from] reqwest::Error),
}

async fn set_password(
    password: &mut Option<String>,
    password_keyring: &keyring::Password,
    default_key: String,
    label: &'static str,
    context: &str,
) -> Result<(), config::Error> {
    let Some(key) = password_keyring.key_or_default(|| default_key) else {
        return Ok(());
    };

    if password.is_some() {
        return Err(config::Error::DuplicateProxyPassword {
            label: label.to_string(),
            context: context.to_string(),
        });
    }

    let pass = keyring::get_password(&key).await?.ok_or_else(|| {
        config::Error::MissingKeyringPasswordEntry {
            label: label.to_string(),
            context: context.to_string(),
            key: key.clone(),
        }
    })?;

    *password = Some(pass);

    Ok(())
}

#[cfg(test)]
mod tests {
    use serde::Deserialize;

    use super::*;

    #[derive(Deserialize)]
    struct Holder {
        #[serde(default, deserialize_with = "deserialize_optional")]
        proxy: Option<Proxy>,
    }

    #[test]
    fn removed_tor_proxy_is_ignored() {
        for src in ["proxy = \"tor\"", "[proxy.tor]"] {
            let holder: Holder = toml::from_str(src).unwrap();
            assert_eq!(holder.proxy, None, "{src}");
        }
    }

    #[test]
    fn socks5_proxy_still_parses() {
        let holder: Holder =
            toml::from_str("[proxy.socks5]\nhost = \"h\"\nport = 1").unwrap();
        assert!(matches!(holder.proxy, Some(Proxy::Socks5 { .. })));
    }

    #[test]
    fn missing_proxy_is_none() {
        let holder: Holder = toml::from_str("").unwrap();
        assert_eq!(holder.proxy, None);
    }
}
