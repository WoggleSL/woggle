//! Text normalisation for flag matching. Every normalised char keeps the byte
//! range of the original char it came from, so matches can be highlighted in
//! the text the user actually sees.

use std::ops::Range;

use unicode_segmentation::UnicodeSegmentation;

/// Which tricks to undo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Options {
    /// Map 4->a, 3->e, 1->i, 0->o, 5/$->s, 7->t, @->a inside words with letters.
    pub leet: bool,
    /// Squash runs of 3+ identical letters to this many (0 = leave alone).
    pub squash: usize,
    /// Join runs of 3+ single letters split by single separators.
    pub join: bool,
}

/// All variants worth trying, plain text first.
pub const VARIANTS: [Options; 12] = {
    let mut out = [Options { leet: false, squash: 0, join: false }; 12];
    let mut i = 0;
    while i < 12 {
        out[i] = Options {
            join: i % 2 == 1,
            leet: (i / 2) % 2 == 1,
            squash: i / 4,
        };
        i += 1;
    }
    out
};

#[derive(Debug, Clone)]
pub struct Norm {
    pub text: String,
    /// Byte offset of each normalised char, plus the final length.
    offs: Vec<usize>,
    /// Original byte range of each normalised char.
    orig: Vec<(usize, usize)>,
}

fn is_zero_width(c: char) -> bool {
    matches!(c, '\u{200B}'..='\u{200F}' | '\u{2060}' | '\u{FEFF}' | '\u{00AD}'
        | '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}' | '\u{034F}')
}

/// Lookalike letters from other scripts and fullwidth forms, as ASCII.
fn confusable(c: char) -> char {
    match c {
        '\u{FF01}'..='\u{FF5E}' => {
            char::from_u32(c as u32 - 0xFEE0).unwrap_or(c)
        }
        'а' | 'α' => 'a',
        'в' => 'b',
        'с' | 'ϲ' => 'c',
        'е' | 'ε' | 'ё' => 'e',
        'н' | 'һ' | 'η' => 'h',
        'і' | 'ι' | 'ї' | 'ı' => 'i',
        'ј' => 'j',
        'к' | 'κ' => 'k',
        'м' => 'm',
        'о' | 'ο' => 'o',
        'р' | 'ρ' => 'p',
        'ѕ' => 's',
        'т' | 'τ' => 't',
        'υ' => 'u',
        'ν' => 'v',
        'х' | 'χ' => 'x',
        'у' | 'γ' => 'y',
        'А' | 'Α' => 'A',
        'В' | 'Β' => 'B',
        'С' => 'C',
        'Е' | 'Ε' => 'E',
        'Н' | 'Η' => 'H',
        'І' | 'Ι' => 'I',
        'К' | 'Κ' => 'K',
        'М' | 'Μ' => 'M',
        'О' | 'Ο' => 'O',
        'Р' | 'Ρ' => 'P',
        'Т' | 'Τ' => 'T',
        'Х' | 'Χ' => 'X',
        'У' | 'Υ' => 'Y',
        _ => c,
    }
}

fn leet(c: char) -> char {
    match c {
        '4' | '@' => 'a',
        '3' => 'e',
        '1' => 'i',
        '0' => 'o',
        '5' | '$' => 's',
        '7' => 't',
        _ => c,
    }
}

type Chars = Vec<(char, usize, usize)>;

fn base(text: &str) -> Chars {
    let mut out = Chars::new();
    for (i, c) in text.char_indices() {
        if is_zero_width(c) {
            continue;
        }
        let end = i + c.len_utf8();
        for l in confusable(c).to_lowercase() {
            out.push((l, i, end));
        }
    }
    out
}

fn apply_leet(chars: &mut Chars) {
    let in_word = |c: char| c.is_alphanumeric() || c == '@' || c == '$';
    let mut i = 0;
    while i < chars.len() {
        if !in_word(chars[i].0) {
            i += 1;
            continue;
        }
        let mut j = i;
        while j < chars.len() && in_word(chars[j].0) {
            j += 1;
        }
        if chars[i..j].iter().any(|c| c.0.is_alphabetic()) {
            for c in &mut chars[i..j] {
                c.0 = leet(c.0);
            }
        }
        i = j;
    }
}

fn squash(chars: Chars, keep: usize) -> Chars {
    let mut out = Chars::new();
    let mut i = 0;
    while i < chars.len() {
        let mut j = i + 1;
        while j < chars.len() && chars[j].0 == chars[i].0 {
            j += 1;
        }
        if j - i >= 3 && chars[i].0.is_alphabetic() {
            out.extend_from_slice(&chars[i..i + keep]);
            // The kept letters cover the whole original run.
            if let Some(last) = out.last_mut() {
                last.2 = chars[j - 1].2;
            }
        } else {
            out.extend_from_slice(&chars[i..j]);
        }
        i = j;
    }
    out
}

fn is_separator(c: char) -> bool {
    matches!(c, ' ' | '.' | '-' | '_' | ',' | '*' | '·' | '/' | '|')
}

fn join(chars: Chars) -> Chars {
    let single = |i: usize| -> bool {
        chars[i].0.is_alphabetic()
            && (i == 0 || !chars[i - 1].0.is_alphanumeric())
            && (i + 1 == chars.len() || !chars[i + 1].0.is_alphanumeric())
    };
    let mut out = Chars::new();
    let mut i = 0;
    while i < chars.len() {
        if single(i) {
            let mut j = i;
            let mut count = 1;
            while j + 2 < chars.len()
                && is_separator(chars[j + 1].0)
                && single(j + 2)
            {
                j += 2;
                count += 1;
            }
            if count >= 3 {
                let mut k = i;
                while k <= j {
                    out.push(chars[k]);
                    k += 2;
                }
                i = j + 1;
                continue;
            }
        }
        out.push(chars[i]);
        i += 1;
    }
    out
}

impl Norm {
    pub fn new(text: &str, opts: Options) -> Self {
        let mut chars = base(text);
        if opts.leet {
            apply_leet(&mut chars);
        }
        if opts.join {
            chars = join(chars);
        }
        if (1..=2).contains(&opts.squash) {
            chars = squash(chars, opts.squash);
        }
        let mut s = String::with_capacity(chars.len());
        let mut offs = Vec::with_capacity(chars.len() + 1);
        let mut orig = Vec::with_capacity(chars.len());
        for (c, a, b) in chars {
            offs.push(s.len());
            s.push(c);
            orig.push((a, b));
        }
        offs.push(s.len());
        Self { text: s, offs, orig }
    }

    /// Original byte range for a byte range of the normalised text.
    pub fn original(&self, start: usize, end: usize) -> Option<Range<usize>> {
        let a = self.offs.binary_search(&start).ok()?;
        let b = self.offs.binary_search(&end).ok()?;
        if b <= a {
            return None;
        }
        Some(self.orig[a].0..self.orig[b - 1].1)
    }

    /// Words of the normalised text with their original ranges.
    pub fn words(&self) -> Vec<(String, Range<usize>)> {
        self.text
            .unicode_word_indices()
            .filter_map(|(i, w)| {
                Some((w.to_string(), self.original(i, i + w.len())?))
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn n(text: &str, leet: bool, squash: usize, join: bool) -> Norm {
        Norm::new(text, Options { leet, squash, join })
    }

    #[test]
    fn stretch() {
        assert_eq!(n("faaaaen", false, 1, false).text, "faen");
        assert_eq!(n("hellooo", false, 2, false).text, "helloo");
        assert_eq!(n("hello", false, 1, false).text, "hello");
        assert_eq!(n("aab", false, 1, false).text, "aab");
    }

    #[test]
    fn leet_only_in_words_with_letters() {
        assert_eq!(n("f4en sh1t", true, 0, false).text, "faen shit");
        assert_eq!(n("n00b", true, 0, false).text, "noob");
        assert_eq!(n("12345 3 @", true, 0, false).text, "12345 3 @");
        assert_eq!(n("$h1t", true, 0, false).text, "shit");
        assert_eq!(n("13yo", false, 0, false).text, "13yo");
    }

    #[test]
    fn separators() {
        assert_eq!(n("f.a.e.n", false, 0, true).text, "faen");
        assert_eq!(n("f a e n", false, 0, true).text, "faen");
        assert_eq!(n("f-a-e-n!", false, 0, true).text, "faen!");
        assert_eq!(n("a b", false, 0, true).text, "a b");
        assert_eq!(n("du er f a e n", false, 0, true).text, "du er faen");
    }

    #[test]
    fn confusables_and_zero_width() {
        assert_eq!(n("fаеn", false, 0, false).text, "faen");
        assert_eq!(n("ｆａｅｎ", false, 0, false).text, "faen");
        assert_eq!(n("fa\u{200B}en", false, 0, false).text, "faen");
        assert_eq!(n("blåbær Øl äö", false, 0, false).text, "blåbær øl äö");
    }

    #[test]
    fn span_mapping() {
        let t = "du er f.a.a.a.e.n ok";
        let norm = n(t, false, 1, true);
        assert_eq!(norm.text, "du er faen ok");
        let w = norm.words();
        let (word, span) = &w[2];
        assert_eq!(word, "faen");
        assert_eq!(&t[span.clone()], "f.a.a.a.e.n");
        let t = "ja faaaaen!";
        let norm = n(t, false, 1, false);
        let w = norm.words();
        assert_eq!(&t[w[1].1.clone()], "faaaaen");
        let t = "x ｆａｅｎ";
        let norm = n(t, false, 0, false);
        assert_eq!(&t[norm.words()[1].1.clone()], "ｆａｅｎ");
    }
}
