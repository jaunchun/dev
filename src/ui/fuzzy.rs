//! Doc: docs/modules/ui-fuzzy.md
pub fn score(query: &str, text: &str) -> Option<i32> {
    let q = query.trim();
    if q.is_empty() {
        return Some(0);
    }
    let lower = text.to_lowercase();
    let hay: Vec<char> = lower.chars().collect();
    let mut total = 0;
    for term in q.split_whitespace() {
        let term = term.to_lowercase();
        total += score_term(&term.chars().collect::<Vec<_>>(), &hay)?;
        if let Some(at) = lower.find(&term) {
            total += 40 + term.chars().count() as i32 * 4;
            if at == 0 || !lower[..at].chars().last().map_or(false, |c| c.is_alphanumeric()) {
                total += 20;
            }
        }
    }
    Some(total)
}

fn score_term(needle: &[char], hay: &[char]) -> Option<i32> {
    let mut pos = 0usize;
    let mut score = 0i32;
    let mut prev_match: Option<usize> = None;
    for &ch in needle {
        let found = hay[pos..].iter().position(|&h| h == ch)? + pos;
        score += 10;
        if let Some(p) = prev_match {
            if found == p + 1 {
                score += 15;
            } else {
                score -= (found - p - 1).min(8) as i32;
            }
        }
        if found == 0 || !hay[found - 1].is_alphanumeric() {
            score += 12;
        }
        if found == 0 {
            score += 6;
        }
        prev_match = Some(found);
        pos = found + 1;
    }
    Some(score)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_query_matches_everything() {
        assert_eq!(score("", "anything"), Some(0));
    }

    #[test]
    fn subsequence_matches_and_misses() {
        assert!(score("qwc", "qwen2.5-coder").is_some());
        assert!(score("zzz", "qwen2.5-coder").is_none());
    }

    #[test]
    fn tighter_and_boundary_matches_rank_higher() {
        let tight = score("cod", "coder").unwrap();
        let loose = score("cod", "c-o-d-er").unwrap();
        assert!(tight > loose);
        let boundary = score("co", "qwen-coder").unwrap();
        let middle = score("co", "qwencoder").unwrap();
        assert!(boundary > middle);
    }

    #[test]
    fn an_exact_name_beats_a_scattered_match() {
        let exact = score("qwen2.5-coder:32b", "ollama/qwen2.5-coder:32b").unwrap();
        let other = score("qwen2.5-coder:32b", "ollama/qwen2.5-coder:1.5b 32k ctx 3 2 b").unwrap();
        assert!(exact > other);
    }

    #[test]
    fn every_term_must_match() {
        assert!(score("ollama qwen", "ollama/qwen2.5-coder").is_some());
        assert!(score("openai qwen", "ollama/qwen2.5-coder").is_none());
    }
}
