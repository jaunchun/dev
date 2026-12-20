//! Doc: docs/modules/ui-diffstat.md
use crate::ui::theme::Theme;
use ratatui::text::{Line, Span};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct DiffStat {
    pub files: u32,
    pub added: u32,
    pub deleted: u32,
}

impl DiffStat {
    pub fn parse_shortstat(text: &str) -> Option<DiffStat> {
        let text = text.trim();
        if text.is_empty() {
            return None;
        }
        let mut stat = DiffStat::default();
        for part in text.split(',') {
            let n: u32 = part.split_whitespace().next()?.parse().ok()?;
            if part.contains("file") {
                stat.files = n;
            } else if part.contains("insertion") {
                stat.added = n;
            } else if part.contains("deletion") {
                stat.deleted = n;
            }
        }
        (stat.files > 0).then_some(stat)
    }

    pub fn squares(&self) -> (usize, usize, usize) {
        let total = (self.added + self.deleted) as f64;
        if total == 0.0 {
            return (0, 0, 5);
        }
        let mut add = ((self.added as f64 / total) * 5.0).round() as usize;
        let mut del = ((self.deleted as f64 / total) * 5.0).round() as usize;
        if self.added > 0 && add == 0 {
            add = 1;
        }
        if self.deleted > 0 && del == 0 {
            del = 1;
        }
        while add + del > 5 {
            if add >= del {
                add -= 1;
            } else {
                del -= 1;
            }
        }
        (add, del, 5 - add - del)
    }

    pub fn line(&self, theme: &Theme) -> Line<'static> {
        let (a, d, e) = self.squares();
        let mut spans = vec![
            Span::styled(
                format!("{} file{}", self.files, if self.files == 1 { "" } else { "s" }),
                theme.dim,
            ),
            Span::raw("  "),
            Span::styled(format!("+{}", self.added), theme.added),
            Span::raw(" "),
            Span::styled(format!("-{}", self.deleted), theme.deleted),
            Span::raw("  "),
        ];
        spans.push(Span::styled(theme.sym.bar_added.repeat(a), theme.added));
        spans.push(Span::styled(theme.sym.bar_deleted.repeat(d), theme.deleted));
        spans.push(Span::styled(theme.sym.bar_empty.repeat(e), theme.dim));
        Line::from(spans)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_all_shapes() {
        let s = DiffStat::parse_shortstat(" 3 files changed, 120 insertions(+), 45 deletions(-)").unwrap();
        assert_eq!((s.files, s.added, s.deleted), (3, 120, 45));
        let s = DiffStat::parse_shortstat(" 1 file changed, 2 insertions(+)").unwrap();
        assert_eq!((s.files, s.added, s.deleted), (1, 2, 0));
        let s = DiffStat::parse_shortstat(" 1 file changed, 7 deletions(-)").unwrap();
        assert_eq!((s.files, s.added, s.deleted), (1, 0, 7));
        assert!(DiffStat::parse_shortstat("").is_none());
    }

    #[test]
    fn squares_always_total_five() {
        for (a, d) in [(1, 0), (0, 9), (120, 45), (1, 1000), (3, 3)] {
            let (x, y, z) = DiffStat { files: 1, added: a, deleted: d }.squares();
            assert_eq!(x + y + z, 5);
        }
    }
}
