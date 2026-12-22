//! Doc: docs/modules/tokens.md
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

/// Estimate how many tokens a text costs. This is a model-independent heuristic that tracks real BPE
/// tokenizers within roughly 15-25% on English and source code, which is far closer than "characters / 3"
/// (that is off by 40% on prose and by 2x on long words or runs of whitespace). It is deliberately not a
/// real tokenizer: every model family tokenizes differently, so [`Calibration`] corrects it per model.
pub fn estimate(text: &str) -> u32 {
    #[derive(PartialEq, Clone, Copy)]
    enum Class {
        Word,
        Digit,
        Space,
        Punct,
        Other,
    }
    let class = |c: char| {
        if c.is_ascii_alphabetic() || (!c.is_ascii() && c.is_alphabetic() && !is_wide(c)) {
            Class::Word
        } else if c.is_ascii_digit() {
            Class::Digit
        } else if c.is_whitespace() {
            Class::Space
        } else if c.is_ascii() {
            Class::Punct
        } else {
            Class::Other
        }
    };
    let mut total = 0f32;
    let mut run_class: Option<Class> = None;
    let mut run_len = 0usize;
    let mut run_newline = false;
    let flush = |c: Option<Class>, len: usize, newline: bool, total: &mut f32| match c {
        Some(Class::Word) => *total += (len as f32 / 4.0).ceil().max(1.0),
        Some(Class::Digit) => *total += (len as f32 / 3.0).ceil().max(1.0),
        Some(Class::Space) => {
            if newline {
                *total += 1.0;
            } else if len >= 4 {
                *total += 1.0;
            }
        }
        Some(Class::Punct) => *total += (len as f32 * 0.65).ceil().max(1.0),
        Some(Class::Other) => *total += len as f32,
        None => {}
    };
    for ch in text.chars() {
        let c = class(ch);
        if Some(c) == run_class {
            run_len += 1;
            run_newline |= ch == '\n';
        } else {
            flush(run_class, run_len, run_newline, &mut total);
            run_class = Some(c);
            run_len = 1;
            run_newline = ch == '\n';
        }
    }
    flush(run_class, run_len, run_newline, &mut total);
    total.ceil() as u32
}

fn is_wide(c: char) -> bool {
    matches!(c as u32, 0x2E80..=0x9FFF | 0xAC00..=0xD7AF | 0xF900..=0xFAFF)
}

/// Cut `text` at a line boundary so that it costs at most `max_tokens`. Returns the text and whether it was cut.
pub fn trim_to_tokens(text: &str, max_tokens: u32) -> (String, bool) {
    if estimate(text) <= max_tokens {
        return (text.to_string(), false);
    }
    let lines: Vec<&str> = text.split_inclusive('\n').collect();
    let (mut lo, mut hi) = (0usize, lines.len());
    while lo < hi {
        let mid = (lo + hi + 1) / 2;
        if estimate(&lines[..mid].concat()) <= max_tokens {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    if lo == 0 {
        // a single enormous line: cut by characters
        let mut cut: String = text.chars().take((max_tokens as usize).saturating_mul(3)).collect();
        while estimate(&cut) > max_tokens && !cut.is_empty() {
            let keep = cut.chars().count() * 9 / 10;
            cut = cut.chars().take(keep).collect();
        }
        return (cut, true);
    }
    (lines[..lo].concat(), true)
}

/// Split `text` into consecutive pieces that each cost at most `max_tokens`, cutting at line boundaries.
pub fn split_by_tokens(text: &str, max_tokens: u32) -> Vec<String> {
    let mut parts = Vec::new();
    let mut rest = text;
    while !rest.is_empty() {
        let (cut, was_cut) = trim_to_tokens(rest, max_tokens.max(1));
        if cut.is_empty() {
            break;
        }
        rest = &rest[cut.len()..];
        parts.push(cut);
        if !was_cut {
            break;
        }
    }
    parts
}

/// Per-model correction factors learned from the token counts providers report back.
#[derive(Debug, Default, Serialize, Deserialize, Clone)]
pub struct Calibration {
    #[serde(default)]
    pub factors: BTreeMap<String, f32>,
}

impl Calibration {
    pub fn path() -> PathBuf {
        crate::config::data_dir().join("token-calibration.json")
    }

    pub fn load() -> Calibration {
        fs::read_to_string(Self::path()).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
    }

    pub fn save(&self) {
        let path = Self::path();
        if let Some(dir) = path.parent() {
            let _ = fs::create_dir_all(dir);
        }
        if let Ok(text) = serde_json::to_string_pretty(self) {
            let _ = fs::write(path, text);
        }
    }

    pub fn factor(&self, model_spec: &str) -> f32 {
        self.factors.get(model_spec).copied().unwrap_or(1.0)
    }

    /// Fold one observation (our estimate vs the provider's real prompt token count) into the factor.
    /// Short prompts are ignored: template overhead dominates them and would skew the ratio.
    pub fn record(&mut self, model_spec: &str, estimated: u32, actual: u32) {
        if estimated < 200 || actual == 0 {
            return;
        }
        let observed = (actual as f32 / estimated as f32).clamp(0.5, 2.0);
        let old = self.factor(model_spec);
        let new = if self.factors.contains_key(model_spec) { 0.7 * old + 0.3 * observed } else { observed };
        self.factors.insert(model_spec.to_string(), new.clamp(0.5, 2.0));
    }

    pub fn estimate_for(&self, model_spec: &str, text: &str) -> u32 {
        (estimate(text) as f32 * self.factor(model_spec)).ceil() as u32
    }
}

/// Calibrated estimate for one model, reading the saved factors.
pub fn estimate_for(model_spec: &str, text: &str) -> u32 {
    Calibration::load().estimate_for(model_spec, text)
}

pub fn learn(model_spec: &str, estimated: u32, actual: Option<u32>) {
    if let Some(a) = actual {
        let mut c = Calibration::load();
        c.record(model_spec, estimated, a);
        c.save();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_and_whitespace_cost_almost_nothing() {
        assert_eq!(estimate(""), 0);
        assert_eq!(estimate("   "), 0);
        assert_eq!(estimate("\n"), 1);
    }

    #[test]
    fn english_prose_is_near_four_characters_per_token() {
        let s = "The quick brown fox jumps over the lazy dog while the committee reviews the quarterly report.";
        let t = estimate(s) as f32;
        let ratio = s.len() as f32 / t;
        assert!((3.0..=5.5).contains(&ratio), "{ratio}");
    }

    #[test]
    fn code_costs_more_per_character_than_prose() {
        let prose = "the committee reviews the quarterly report every single week without fail";
        let code = "fn main() { let v: Vec<u8> = x.iter().map(|b| b + 1).collect(); println!(\"{:?}\", v); }";
        assert!(estimate(code) as f32 / code.len() as f32 > estimate(prose) as f32 / prose.len() as f32);
    }

    #[test]
    fn long_identifiers_and_digits_are_not_one_token() {
        assert!(estimate("internationalization") >= 4);
        assert!(estimate("1234567890") >= 3);
    }

    #[test]
    fn runs_of_dashes_merge_and_cjk_costs_one_per_character() {
        assert!(estimate("--------------------") < 20);
        assert_eq!(estimate("你好世界"), 4);
    }

    #[test]
    fn trimming_cuts_at_a_line_and_stays_under_budget() {
        let text: String = (0..200).map(|i| format!("line number {i} with some words\n")).collect();
        let (cut, was_cut) = trim_to_tokens(&text, 100);
        assert!(was_cut && estimate(&cut) <= 100 && cut.ends_with('\n'));
        let (same, was_cut) = trim_to_tokens("short\n", 100);
        assert!(!was_cut && same == "short\n");
    }

    #[test]
    fn one_gigantic_line_is_cut_by_characters() {
        let (cut, was_cut) = trim_to_tokens(&"abcdefgh ".repeat(5000), 50);
        assert!(was_cut && estimate(&cut) <= 50 && !cut.is_empty());
    }

    #[test]
    fn splitting_covers_the_whole_text_in_order() {
        let text: String = (0..300).map(|i| format!("line {i} has some words in it\n")).collect();
        let parts = split_by_tokens(&text, 200);
        assert!(parts.len() > 3);
        assert_eq!(parts.concat(), text);
        assert!(parts.iter().all(|p| estimate(p) <= 200));
        assert_eq!(split_by_tokens("tiny\n", 200), vec!["tiny\n".to_string()]);
        assert!(split_by_tokens("", 200).is_empty());
    }

    #[test]
    fn calibration_learns_and_ignores_tiny_prompts() {
        let mut c = Calibration::default();
        c.record("m", 100, 500);
        assert_eq!(c.factor("m"), 1.0);
        c.record("m", 1000, 1300);
        assert!((c.factor("m") - 1.3).abs() < 0.001);
        c.record("m", 1000, 1000);
        assert!((c.factor("m") - 1.21).abs() < 0.01);
        assert_eq!(c.estimate_for("other", "hello world"), estimate("hello world"));
        c.record("wild", 1000, 50_000);
        assert_eq!(c.factor("wild"), 2.0);
    }
}
