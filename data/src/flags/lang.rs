//! Language guessing with character trigram profiles.

use std::collections::HashMap;

type Profile = HashMap<[char; 3], f32>;

/// Fewest letters a message needs before its language is guessed.
pub const MIN_LETTERS: usize = 15;
/// Least similarity the best language needs.
const MIN_SCORE: f32 = 0.1;
/// How far the best language must be ahead of the best allowed one.
const MIN_MARGIN: f32 = 0.04;

fn counts(text: &str) -> Profile {
    let mut p = Profile::new();
    for word in text.to_lowercase().split(|c: char| !c.is_alphabetic()) {
        if word.is_empty() {
            continue;
        }
        let mut cs = vec![' '];
        cs.extend(word.chars());
        cs.push(' ');
        for w in cs.windows(3) {
            *p.entry([w[0], w[1], w[2]]).or_default() += 1.0;
        }
    }
    p
}

/// Dampened, length-normalised vector.
fn vector(text: &str) -> Profile {
    let mut p = counts(text);
    for v in p.values_mut() {
        *v = v.sqrt();
    }
    let norm = p.values().map(|v| v * v).sum::<f32>().sqrt();
    if norm > 0.0 {
        for v in p.values_mut() {
            *v /= norm;
        }
    }
    p
}

#[derive(Debug, Default)]
pub struct Model {
    langs: Vec<(&'static str, Profile)>,
}

impl Model {
    /// `sources`: per language the sample text and the common words.
    pub fn new(sources: &[(&'static str, String)]) -> Self {
        let raw: Vec<(&'static str, Profile)> =
            sources.iter().map(|(l, text)| (*l, vector(text))).collect();
        // Subtract the average profile so only what tells languages apart
        // is left (Norwegian and Danish share most of their trigrams).
        let mut mean = Profile::new();
        for (_, p) in &raw {
            for (k, v) in p {
                *mean.entry(*k).or_default() += v / raw.len() as f32;
            }
        }
        let langs = raw
            .into_iter()
            .map(|(l, p)| {
                let mut c: Profile = mean
                    .iter()
                    .map(|(k, m)| (*k, p.get(k).copied().unwrap_or(0.0) - m))
                    .collect();
                let norm = c.values().map(|v| v * v).sum::<f32>().sqrt();
                if norm > 0.0 {
                    c.values_mut().for_each(|v| *v /= norm);
                }
                (l, c)
            })
            .collect();
        Self { langs }
    }

    /// Similarity to every language, or None when the text is too short.
    pub fn scores(&self, text: &str) -> Option<Vec<(&'static str, f32)>> {
        if text.chars().filter(|c| c.is_alphabetic()).count() < MIN_LETTERS {
            return None;
        }
        let v = vector(text);
        Some(
            self.langs
                .iter()
                .map(|(l, p)| {
                    let dot: f32 =
                        v.iter().filter_map(|(k, a)| p.get(k).map(|b| a * b)).sum();
                    (*l, dot)
                })
                .collect(),
        )
    }

    /// The language the text looks like when it is clearly not an allowed one.
    pub fn wrong(
        &self,
        text: &str,
        allowed: &[String],
    ) -> Option<&'static str> {
        let scores = self.scores(text)?;
        let (best, best_score) =
            scores.iter().copied().max_by(|a, b| a.1.total_cmp(&b.1))?;
        if allowed.iter().any(|a| a == best) {
            return None;
        }
        let best_allowed = scores
            .iter()
            .filter(|(l, _)| allowed.iter().any(|a| a == l))
            .map(|(_, s)| *s)
            .fold(f32::NEG_INFINITY, f32::max);
        (best_score >= MIN_SCORE && best_score - best_allowed >= MIN_MARGIN)
            .then_some(best)
    }

    /// Best matching language, for tests.
    #[cfg(test)]
    pub fn best(&self, text: &str) -> Option<&'static str> {
        self.scores(text)?
            .into_iter()
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(l, _)| l)
    }
}
