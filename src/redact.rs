//! Doc: docs/modules/redact.md
use regex::Regex;
use std::sync::OnceLock;

fn patterns() -> &'static Vec<Regex> {
    static P: OnceLock<Vec<Regex>> = OnceLock::new();
    P.get_or_init(|| {
        [
            r"-----BEGIN [A-Z ]*PRIVATE KEY-----[\s\S]*?-----END [A-Z ]*PRIVATE KEY-----",
            r"\b(?:sk-[A-Za-z0-9_\-]{16,}|gh[pousr]_[A-Za-z0-9]{20,}|xox[abprs]-[A-Za-z0-9\-]{10,}|AKIA[0-9A-Z]{16}|AIza[0-9A-Za-z_\-]{30,})\b",
        ]
        .iter()
        .map(|p| Regex::new(p).unwrap())
        .collect()
    })
}

fn assignment() -> &'static Regex {
    static A: OnceLock<Regex> = OnceLock::new();
    A.get_or_init(|| {
        Regex::new(r#"(?i)((?:api[_-]?key|secret|token|passwd|password|pwd|auth[_-]?key|private[_-]?key)[A-Za-z0-9_]*\s*[:=]\s*)(?:"[^"\n]*"|'[^'\n]*'|[^\s,;]+)"#).unwrap()
    })
}

pub fn redact(text: &str) -> (String, usize) {
    let mut count = 0usize;
    let mut out = text.to_string();
    for re in patterns() {
        count += re.find_iter(&out).count();
        out = re.replace_all(&out, "[REDACTED]").to_string();
    }
    count += assignment().find_iter(&out).filter(|m| !m.as_str().ends_with("[REDACTED]")).count();
    out = assignment().replace_all(&out, "${1}[REDACTED]").to_string();
    (out, count)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn redacts_assignments_and_token_shapes() {
        let (out, n) = redact("API_KEY=abc123\npassword: \"hunter2\"\nx = sk-abcdefghijklmnopqrstuv\nplain = 1");
        assert!(out.contains("API_KEY=[REDACTED]"));
        assert!(out.contains("password: [REDACTED]"));
        assert!(!out.contains("sk-abc"));
        assert!(out.contains("plain = 1"));
        assert_eq!(n, 3);
    }

    #[test]
    fn redacts_private_key_blocks() {
        let (out, n) = redact("a\n-----BEGIN RSA PRIVATE KEY-----\nAAA\nBBB\n-----END RSA PRIVATE KEY-----\nb");
        assert_eq!(out, "a\n[REDACTED]\nb");
        assert_eq!(n, 1);
    }

    #[test]
    fn leaves_clean_text_alone() {
        let (out, n) = redact("fn main() { println!(\"hi\"); }");
        assert_eq!(n, 0);
        assert!(out.contains("println"));
    }
}
