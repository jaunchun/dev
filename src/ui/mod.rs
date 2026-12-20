//! Doc: docs/modules/ui-popup.md
pub mod ansi;
pub mod diffstat;
pub mod fuzzy;
pub mod popup;
pub mod theme;

pub use diffstat::DiffStat;
pub use popup::{Check, Choice, FuzzyItem, InputOpts};

use crate::ctx::Ctx;
use anyhow::Result;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    Ok,
    Info,
    Warn,
    Bad,
}

pub fn select(ctx: &Ctx, question: &str, choices: Vec<Choice>, default: usize, stat: Option<DiffStat>) -> Result<usize> {
    anyhow::ensure!(!choices.is_empty(), "internal error: \"{question}\" was given no options");
    popup::run(ctx, popup::Select::new(question, choices, default, ctx.config.ui.hotkeys), stat)
}

pub fn confirm(ctx: &Ctx, question: &str, default_yes: bool, stat: Option<DiffStat>) -> Result<bool> {
    let choices = vec![Choice::new("Yes").key('y'), Choice::new("No").key('n')];
    let idx = select(ctx, question, choices, if default_yes { 0 } else { 1 }, stat)?;
    Ok(idx == 0)
}

pub fn multi(ctx: &Ctx, question: &str, items: Vec<Check>, stat: Option<DiffStat>) -> Result<Vec<bool>> {
    anyhow::ensure!(!items.is_empty(), "internal error: \"{question}\" was given no options");
    popup::run(ctx, popup::Multi::new(question, items), stat)
}

pub fn input(ctx: &Ctx, question: &str, opts: InputOpts, stat: Option<DiffStat>) -> Result<String> {
    popup::run(ctx, popup::Input::new(question, opts), stat)
}

pub fn fuzzy_pick(ctx: &Ctx, question: &str, items: Vec<FuzzyItem>, info_rows: u16, stat: Option<DiffStat>) -> Result<usize> {
    anyhow::ensure!(!items.is_empty(), "nothing to pick from for \"{question}\"");
    popup::run(ctx, popup::Fuzzy::new(question, items, ctx.config.ui.list_rows, info_rows), stat)
}
