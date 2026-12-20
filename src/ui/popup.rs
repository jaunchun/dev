//! Doc: docs/modules/ui-popup.md
use crate::ctx::Ctx;
use crate::error::DevError;
use crate::ui::{ansi, fuzzy, DiffStat, Level};
use crate::ui::theme::Theme;
use anyhow::Result;
use ratatui::backend::CrosstermBackend;
use ratatui::crossterm::event::{
    self, DisableMouseCapture, EnableMouseCapture, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers, MouseButton,
    MouseEvent, MouseEventKind,
};
use ratatui::crossterm::execute;
use ratatui::crossterm::terminal::{disable_raw_mode, enable_raw_mode, size};
use ratatui::layout::{Position, Rect};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Paragraph};
use ratatui::{Frame, Terminal, TerminalOptions, Viewport};
use std::io::{stdout, Stdout};

pub enum Step<T> {
    Continue,
    Done(T),
    Cancel,
}

pub trait Prompt {
    type Out;
    fn question(&self) -> &str;
    fn height(&mut self, width: u16) -> u16;
    fn draw(&mut self, f: &mut Frame, area: Rect, theme: &Theme);
    fn on_key(&mut self, key: KeyEvent) -> Step<Self::Out>;
    fn on_mouse(&mut self, m: MouseEvent) -> Step<Self::Out>;
    fn hint(&self) -> String;
    fn answer_text(&self, out: &Self::Out) -> String;
}

struct Guard {
    term: Terminal<CrosstermBackend<Stdout>>,
    mouse: bool,
}

impl Guard {
    fn open(height: u16, mouse: bool) -> Result<Self> {
        enable_raw_mode()?;
        if mouse {
            let _ = execute!(stdout(), EnableMouseCapture);
        }
        let term = Terminal::with_options(
            CrosstermBackend::new(stdout()),
            TerminalOptions { viewport: Viewport::Inline(height) },
        );
        match term {
            Ok(term) => Ok(Guard { term, mouse }),
            Err(e) => {
                if mouse {
                    let _ = execute!(stdout(), DisableMouseCapture);
                }
                let _ = disable_raw_mode();
                Err(e.into())
            }
        }
    }
}

impl Drop for Guard {
    fn drop(&mut self) {
        let _ = self.term.clear();
        if self.mouse {
            let _ = execute!(stdout(), DisableMouseCapture);
        }
        let _ = disable_raw_mode();
    }
}

pub fn run<P: Prompt>(ctx: &Ctx, mut p: P, stat: Option<DiffStat>) -> Result<P::Out> {
    if !ctx.interactive {
        return Err(DevError::NotInteractive(format!(
            "\"{}\" needs an interactive terminal; pass the option as a flag instead",
            p.question()
        ))
        .into());
    }
    let (tw, th) = size().unwrap_or((80, 24));
    let box_w = tw.min(ctx.config.ui.max_width).max(30);
    let body_h = p.height(box_w.saturating_sub(4));
    let pos = ctx.config.ui.diffstat.as_str();
    let stat = if pos == "off" { None } else { stat };
    let strip_h = stat.is_some() as u16;
    let total = (strip_h + body_h + 3).min(th.saturating_sub(1)).max(5);
    let at_top = pos != "bottom";
    let theme = &ctx.theme;

    let outcome: Result<P::Out, DevError> = {
        let mut g = Guard::open(total, ctx.config.ui.mouse)?;
        loop {
            let hint = p.hint();
            g.term.draw(|f| draw_frame(f, &mut p, theme, stat, at_top, box_w, &hint))?;
            let step = match event::read()? {
                Event::Key(k) if k.kind != KeyEventKind::Release => {
                    let ctrl = k.modifiers.contains(KeyModifiers::CONTROL);
                    if k.code == KeyCode::Esc || (ctrl && matches!(k.code, KeyCode::Char('c') | KeyCode::Char('d'))) {
                        Step::Cancel
                    } else {
                        p.on_key(k)
                    }
                }
                Event::Mouse(m) => p.on_mouse(m),
                _ => Step::Continue,
            };
            match step {
                Step::Continue => {}
                Step::Done(v) => break Ok(v),
                Step::Cancel => break Err(DevError::Cancelled),
            }
        }
    };
    let out = outcome?;
    let color = ansi::color_enabled() && !theme.plain;
    println!(
        "{} {} {}",
        ansi::paint(theme.ok, &theme.sym.check, color),
        ansi::paint(theme.dim, &format!("{}:", p.question().trim_end_matches('?')), color),
        ansi::paint(theme.accent, &p.answer_text(&out), color),
    );
    Ok(out)
}

fn draw_frame<P: Prompt>(f: &mut Frame, p: &mut P, theme: &Theme, stat: Option<DiffStat>, at_top: bool, box_w: u16, hint: &str) {
    let area = f.area();
    let width = box_w.min(area.width);
    let strip_h = stat.is_some() as u16;
    if area.height <= strip_h + 2 {
        return;
    }
    let (strip_y, box_y) = if at_top { (area.y, area.y + strip_h) } else { (area.y + area.height - 1, area.y) };
    let box_h = area.height - strip_h;
    if let Some(s) = stat {
        f.render_widget(Paragraph::new(s.line(theme)), Rect::new(area.x + 1, strip_y, width.saturating_sub(1), 1));
    }
    let rect = Rect::new(area.x, box_y, width, box_h);
    let block = Block::bordered().border_type(theme.border_type).border_style(theme.border);
    let inner = block.inner(rect);
    f.render_widget(block, rect);
    let inner = Rect::new(inner.x + 1, inner.y, inner.width.saturating_sub(2), inner.height);
    if inner.height < 2 {
        return;
    }
    let body = Rect::new(inner.x, inner.y, inner.width, inner.height - 1);
    p.draw(f, body, theme);
    let foot = Rect::new(inner.x, inner.y + inner.height - 1, inner.width, 1);
    f.render_widget(Paragraph::new(Line::styled(hint.to_string(), theme.hint)), foot);
}

fn tw(s: &str) -> usize {
    Span::raw(s.to_string()).width()
}

fn clip(area: Rect, r: Rect) -> Rect {
    area.intersection(r)
}

fn row(area: Rect, dy: u16) -> Rect {
    clip(area, Rect::new(area.x, area.y + dy, area.width, 1))
}

fn hit(hits: &[(Rect, usize)], m: &MouseEvent) -> Option<usize> {
    let pos = Position::new(m.column, m.row);
    hits.iter().find(|(r, _)| r.contains(pos)).map(|(_, i)| *i)
}

fn ctrl(k: &KeyEvent) -> bool {
    k.modifiers.contains(KeyModifiers::CONTROL)
}

#[derive(Clone)]
pub struct Choice {
    pub label: String,
    pub hint: String,
    pub key: Option<char>,
    pub badge: Option<String>,
}

impl Choice {
    pub fn new(label: impl Into<String>) -> Self {
        Choice { label: label.into(), hint: String::new(), key: None, badge: None }
    }
    pub fn hint(mut self, h: impl Into<String>) -> Self {
        self.hint = h.into();
        self
    }
    pub fn key(mut self, c: char) -> Self {
        self.key = Some(c.to_ascii_lowercase());
        self
    }
    pub fn badge(mut self, b: impl Into<String>) -> Self {
        self.badge = Some(b.into());
        self
    }
}

fn assign_keys(keys: &mut [Option<char>], labels: &[&str]) {
    let mut used: Vec<char> = keys.iter().flatten().copied().collect();
    for (slot, label) in keys.iter_mut().zip(labels) {
        if slot.is_none() {
            let pick = label
                .chars()
                .filter(|c| c.is_alphabetic())
                .map(|c| c.to_ascii_lowercase())
                .find(|c| !used.contains(c));
            if let Some(c) = pick {
                used.push(c);
                *slot = Some(c);
            }
        }
    }
}

pub struct Select {
    q: String,
    choices: Vec<Choice>,
    cursor: usize,
    vertical: bool,
    hotkeys: bool,
    hits: Vec<(Rect, usize)>,
}

impl Select {
    pub fn new(q: &str, mut choices: Vec<Choice>, default: usize, hotkeys: bool) -> Self {
        let labels: Vec<String> = choices.iter().map(|c| c.label.clone()).collect();
        let mut keys: Vec<Option<char>> = choices.iter().map(|c| c.key).collect();
        assign_keys(&mut keys, &labels.iter().map(String::as_str).collect::<Vec<_>>());
        for (c, k) in choices.iter_mut().zip(keys) {
            c.key = k;
        }
        let cursor = default.min(choices.len().saturating_sub(1));
        Select { q: q.to_string(), choices, cursor, vertical: false, hotkeys, hits: Vec::new() }
    }

    fn chip_width(&self, i: usize) -> usize {
        let c = &self.choices[i];
        let mut w = 2 + tw(&c.label);
        if self.hotkeys && i < 9 {
            w += 2;
        }
        if let Some(b) = &c.badge {
            w += 1 + tw(b);
        }
        w
    }

    fn step(&mut self, delta: isize) {
        let n = self.choices.len() as isize;
        self.cursor = ((self.cursor as isize + delta).rem_euclid(n)) as usize;
    }
}

impl Prompt for Select {
    type Out = usize;

    fn question(&self) -> &str {
        &self.q
    }

    fn height(&mut self, width: u16) -> u16 {
        let n = self.choices.len();
        let total: usize = (0..n).map(|i| self.chip_width(i)).sum::<usize>() + 3 * n.saturating_sub(1);
        self.vertical = total > width as usize;
        let opts = if self.vertical { n as u16 } else { 1 };
        2 + opts + 2
    }

    fn draw(&mut self, f: &mut Frame, area: Rect, th: &Theme) {
        f.render_widget(Paragraph::new(Line::styled(self.q.clone(), th.question)), row(area, 0));
        self.hits.clear();
        let y0 = 2u16;
        let mut opts_h = 1u16;
        if !self.vertical {
            let mut spans: Vec<Span> = Vec::new();
            let mut x = 0u16;
            for (i, c) in self.choices.iter().enumerate() {
                if i > 0 {
                    spans.push(Span::styled(format!(" {} ", th.sym.sep), th.dim));
                    x += 3;
                }
                let sel = i == self.cursor;
                let base = if sel { th.selected } else { th.option };
                let mut chip = vec![Span::styled(" ", base)];
                if self.hotkeys && i < 9 {
                    chip.push(Span::styled(format!("{} ", i + 1), if sel { base } else { th.number }));
                }
                chip.push(Span::styled(c.label.clone(), base));
                if let Some(b) = &c.badge {
                    chip.push(Span::styled(format!(" {b}"), if sel { base } else { th.badge }));
                }
                chip.push(Span::styled(" ", base));
                let cw: u16 = chip.iter().map(|s| s.width() as u16).sum();
                self.hits.push((clip(area, Rect::new(area.x + x, area.y + y0, cw, 1)), i));
                x += cw;
                spans.extend(chip);
            }
            f.render_widget(Paragraph::new(Line::from(spans)), row(area, y0));
        } else {
            opts_h = self.choices.len() as u16;
            for (i, c) in self.choices.iter().enumerate() {
                let sel = i == self.cursor;
                let base = if sel { th.selected } else { th.option };
                let mut spans = vec![Span::styled(
                    format!("{} ", if sel { th.sym.pointer.as_str() } else { " " }),
                    th.accent,
                )];
                spans.push(Span::styled(" ", base));
                if self.hotkeys && i < 9 {
                    spans.push(Span::styled(format!("{} ", i + 1), if sel { base } else { th.number }));
                }
                spans.push(Span::styled(c.label.clone(), base));
                if let Some(b) = &c.badge {
                    spans.push(Span::styled(format!(" {b}"), if sel { base } else { th.badge }));
                }
                spans.push(Span::styled(" ", base));
                if !c.hint.is_empty() {
                    spans.push(Span::styled(format!("  {}", c.hint), th.dim));
                }
                let r = row(area, y0 + i as u16);
                self.hits.push((r, i));
                f.render_widget(Paragraph::new(Line::from(spans)), r);
            }
        }
        if !self.vertical {
            if let Some(c) = self.choices.get(self.cursor) {
                if !c.hint.is_empty() {
                    f.render_widget(
                        Paragraph::new(Line::styled(format!("{} {}", th.sym.info, c.hint), th.dim)),
                        row(area, y0 + opts_h),
                    );
                }
            }
        }
    }

    fn on_key(&mut self, k: KeyEvent) -> Step<usize> {
        match k.code {
            KeyCode::Left | KeyCode::Up | KeyCode::BackTab => self.step(-1),
            KeyCode::Right | KeyCode::Down | KeyCode::Tab => self.step(1),
            KeyCode::Home => self.cursor = 0,
            KeyCode::End => self.cursor = self.choices.len() - 1,
            KeyCode::Enter => return Step::Done(self.cursor),
            KeyCode::Char(c) if !ctrl(&k) => {
                if let Some(d) = c.to_digit(10) {
                    let i = d as usize;
                    if i >= 1 && i <= self.choices.len() && self.hotkeys {
                        return Step::Done(i - 1);
                    }
                }
                let lc = c.to_ascii_lowercase();
                if let Some(i) = self.choices.iter().position(|ch| ch.key == Some(lc)) {
                    return Step::Done(i);
                }
            }
            _ => {}
        }
        Step::Continue
    }

    fn on_mouse(&mut self, m: MouseEvent) -> Step<usize> {
        match m.kind {
            MouseEventKind::Down(MouseButton::Left) => {
                if let Some(i) = hit(&self.hits, &m) {
                    return Step::Done(i);
                }
            }
            MouseEventKind::ScrollUp => self.step(-1),
            MouseEventKind::ScrollDown => self.step(1),
            _ => {}
        }
        Step::Continue
    }

    fn hint(&self) -> String {
        if self.vertical {
            "↑↓ move   ↵ select   esc cancel".into()
        } else {
            "← → move options   ↵ select   esc cancel".into()
        }
    }

    fn answer_text(&self, out: &usize) -> String {
        self.choices[*out].label.clone()
    }
}

#[derive(Clone)]
pub struct Check {
    pub label: String,
    pub hint: String,
    pub checked: bool,
}

impl Check {
    pub fn new(label: impl Into<String>, checked: bool) -> Self {
        Check { label: label.into(), hint: String::new(), checked }
    }
    pub fn hint(mut self, h: impl Into<String>) -> Self {
        self.hint = h.into();
        self
    }
}

pub struct Multi {
    q: String,
    items: Vec<Check>,
    cursor: usize,
    hits: Vec<(Rect, usize)>,
}

impl Multi {
    pub fn new(q: &str, items: Vec<Check>) -> Self {
        Multi { q: q.to_string(), items, cursor: 0, hits: Vec::new() }
    }
    fn step(&mut self, d: isize) {
        let n = self.items.len() as isize;
        self.cursor = ((self.cursor as isize + d).rem_euclid(n)) as usize;
    }
}

impl Prompt for Multi {
    type Out = Vec<bool>;

    fn question(&self) -> &str {
        &self.q
    }

    fn height(&mut self, _width: u16) -> u16 {
        2 + self.items.len() as u16 + 2
    }

    fn draw(&mut self, f: &mut Frame, area: Rect, th: &Theme) {
        f.render_widget(Paragraph::new(Line::styled(self.q.clone(), th.question)), row(area, 0));
        self.hits.clear();
        for (i, it) in self.items.iter().enumerate() {
            let sel = i == self.cursor;
            let mark = if it.checked { &th.sym.checked } else { &th.sym.unchecked };
            let base = if sel { th.selected } else { th.option };
            let mut spans = vec![
                Span::styled(format!("{} ", if sel { th.sym.pointer.as_str() } else { " " }), th.accent),
                Span::styled(format!(" {} ", mark), if it.checked && !sel { th.ok } else { base }),
                Span::styled(format!("{} ", it.label), base),
            ];
            if !it.hint.is_empty() {
                spans.push(Span::styled(format!(" {}", it.hint), th.dim));
            }
            let r = row(area, 2 + i as u16);
            self.hits.push((r, i));
            f.render_widget(Paragraph::new(Line::from(spans)), r);
        }
    }

    fn on_key(&mut self, k: KeyEvent) -> Step<Vec<bool>> {
        match k.code {
            KeyCode::Up | KeyCode::BackTab => self.step(-1),
            KeyCode::Down | KeyCode::Tab => self.step(1),
            KeyCode::Char(' ') => self.items[self.cursor].checked ^= true,
            KeyCode::Char(c) if !ctrl(&k) => {
                if let Some(d) = c.to_digit(10) {
                    let i = d as usize;
                    if i >= 1 && i <= self.items.len() {
                        self.cursor = i - 1;
                        self.items[i - 1].checked ^= true;
                    }
                }
            }
            KeyCode::Enter => return Step::Done(self.items.iter().map(|i| i.checked).collect()),
            _ => {}
        }
        Step::Continue
    }

    fn on_mouse(&mut self, m: MouseEvent) -> Step<Vec<bool>> {
        match m.kind {
            MouseEventKind::Down(MouseButton::Left) => {
                if let Some(i) = hit(&self.hits, &m) {
                    self.cursor = i;
                    self.items[i].checked ^= true;
                }
            }
            MouseEventKind::ScrollUp => self.step(-1),
            MouseEventKind::ScrollDown => self.step(1),
            _ => {}
        }
        Step::Continue
    }

    fn hint(&self) -> String {
        "↑↓ move   space toggle   1-9 toggle   ↵ confirm   esc cancel".into()
    }

    fn answer_text(&self, out: &Vec<bool>) -> String {
        let on: Vec<&str> = self.items.iter().zip(out).filter(|(_, c)| **c).map(|(i, _)| i.label.as_str()).collect();
        if on.is_empty() {
            "nothing".into()
        } else if on.len() == self.items.len() {
            format!("all {}", on.len())
        } else {
            let joined = on.join(", ");
            if joined.chars().count() > 52 {
                format!("{}…", joined.chars().take(51).collect::<String>())
            } else {
                joined
            }
        }
    }
}

pub struct InputOpts {
    pub default: String,
    pub placeholder: String,
    pub mask: bool,
    pub validate: Option<Box<dyn Fn(&str) -> Option<String>>>,
}

impl Default for InputOpts {
    fn default() -> Self {
        InputOpts { default: String::new(), placeholder: String::new(), mask: false, validate: None }
    }
}

impl InputOpts {
    pub fn with_default(d: &str) -> Self {
        InputOpts { default: d.to_string(), ..Default::default() }
    }
}

pub struct Input {
    q: String,
    text: Vec<char>,
    pos: usize,
    opts: InputOpts,
    err: Option<String>,
}

impl Input {
    pub fn new(q: &str, opts: InputOpts) -> Self {
        let text: Vec<char> = opts.default.chars().collect();
        let pos = text.len();
        Input { q: q.to_string(), text, pos, opts, err: None }
    }
    fn shown(&self) -> String {
        if self.opts.mask {
            "•".repeat(self.text.len())
        } else {
            self.text.iter().collect()
        }
    }
}

impl Prompt for Input {
    type Out = String;

    fn question(&self) -> &str {
        &self.q
    }

    fn height(&mut self, _width: u16) -> u16 {
        5
    }

    fn draw(&mut self, f: &mut Frame, area: Rect, th: &Theme) {
        f.render_widget(Paragraph::new(Line::styled(self.q.clone(), th.question)), row(area, 0));
        let shown = self.shown();
        let content = if shown.is_empty() {
            Span::styled(self.opts.placeholder.clone(), th.dim)
        } else {
            Span::styled(shown.clone(), th.option)
        };
        f.render_widget(
            Paragraph::new(Line::from(vec![Span::styled(format!("{} ", th.sym.pointer), th.accent), content])),
            row(area, 2),
        );
        if let Some(e) = &self.err {
            f.render_widget(Paragraph::new(Line::styled(format!("{} {e}", th.sym.cross), th.err)), row(area, 3));
        }
        let before: String = if self.opts.mask {
            "•".repeat(self.pos)
        } else {
            self.text[..self.pos].iter().collect()
        };
        let x = (area.x + 2 + tw(&before) as u16).min(area.x + area.width.saturating_sub(1));
        f.set_cursor_position(Position::new(x, area.y + 2));
    }

    fn on_key(&mut self, k: KeyEvent) -> Step<String> {
        self.err = None;
        match k.code {
            KeyCode::Enter => {
                let value: String = self.text.iter().collect();
                if let Some(v) = &self.opts.validate {
                    if let Some(msg) = v(&value) {
                        self.err = Some(msg);
                        return Step::Continue;
                    }
                }
                return Step::Done(value);
            }
            KeyCode::Char('u') if ctrl(&k) => {
                self.text.drain(..self.pos);
                self.pos = 0;
            }
            KeyCode::Char('a') if ctrl(&k) => self.pos = 0,
            KeyCode::Char('e') if ctrl(&k) => self.pos = self.text.len(),
            KeyCode::Char(c) if !ctrl(&k) => {
                self.text.insert(self.pos, c);
                self.pos += 1;
            }
            KeyCode::Backspace => {
                if self.pos > 0 {
                    self.pos -= 1;
                    self.text.remove(self.pos);
                }
            }
            KeyCode::Delete => {
                if self.pos < self.text.len() {
                    self.text.remove(self.pos);
                }
            }
            KeyCode::Left => self.pos = self.pos.saturating_sub(1),
            KeyCode::Right => self.pos = (self.pos + 1).min(self.text.len()),
            KeyCode::Home => self.pos = 0,
            KeyCode::End => self.pos = self.text.len(),
            _ => {}
        }
        Step::Continue
    }

    fn on_mouse(&mut self, _m: MouseEvent) -> Step<String> {
        Step::Continue
    }

    fn hint(&self) -> String {
        "↵ confirm   ctrl+u clear   esc cancel".into()
    }

    fn answer_text(&self, out: &String) -> String {
        if self.opts.mask {
            "•".repeat(out.chars().count().min(8))
        } else {
            out.clone()
        }
    }
}

#[derive(Clone)]
pub struct Info {
    pub level: Level,
    pub text: String,
}

#[derive(Clone)]
pub struct FuzzyItem {
    pub label: String,
    pub detail: String,
    pub info: Vec<Info>,
}

impl FuzzyItem {
    pub fn new(label: impl Into<String>, detail: impl Into<String>) -> Self {
        FuzzyItem { label: label.into(), detail: detail.into(), info: Vec::new() }
    }
    pub fn info(mut self, level: Level, text: impl Into<String>) -> Self {
        self.info.push(Info { level, text: text.into() });
        self
    }
}

pub struct Fuzzy {
    q: String,
    items: Vec<FuzzyItem>,
    query: Vec<char>,
    filtered: Vec<usize>,
    cursor: usize,
    top: usize,
    rows: u16,
    info_rows: u16,
    hits: Vec<(Rect, usize)>,
}

impl Fuzzy {
    pub fn new(q: &str, items: Vec<FuzzyItem>, max_rows: u16, info_rows: u16) -> Self {
        let rows = (items.len() as u16).clamp(1, max_rows.max(3));
        let mut s = Fuzzy {
            q: q.to_string(),
            items,
            query: Vec::new(),
            filtered: Vec::new(),
            cursor: 0,
            top: 0,
            rows,
            info_rows,
            hits: Vec::new(),
        };
        s.refilter();
        s
    }

    fn refilter(&mut self) {
        let query: String = self.query.iter().collect();
        let mut scored: Vec<(i32, usize)> = self
            .items
            .iter()
            .enumerate()
            .filter_map(|(i, it)| fuzzy::score(&query, &format!("{} {}", it.label, it.detail)).map(|s| (s, i)))
            .collect();
        scored.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
        self.filtered = scored.into_iter().map(|(_, i)| i).collect();
        self.cursor = 0;
        self.top = 0;
    }

    fn step(&mut self, d: isize) {
        if self.filtered.is_empty() {
            return;
        }
        let n = self.filtered.len() as isize;
        self.cursor = ((self.cursor as isize + d).rem_euclid(n)) as usize;
        self.scroll_into_view();
    }

    fn scroll_into_view(&mut self) {
        let rows = self.rows as usize;
        if self.cursor < self.top {
            self.top = self.cursor;
        } else if self.cursor >= self.top + rows {
            self.top = self.cursor + 1 - rows;
        }
    }
}

impl Prompt for Fuzzy {
    type Out = usize;

    fn question(&self) -> &str {
        &self.q
    }

    fn height(&mut self, _width: u16) -> u16 {
        2 + self.rows + self.info_rows + 1
    }

    fn draw(&mut self, f: &mut Frame, area: Rect, th: &Theme) {
        f.render_widget(Paragraph::new(Line::styled(self.q.clone(), th.question)), row(area, 0));
        let query: String = self.query.iter().collect();
        f.render_widget(
            Paragraph::new(Line::from(vec![
                Span::styled("/ ", th.accent),
                Span::styled(query.clone(), th.option),
                Span::styled(format!("   {}/{}", self.filtered.len(), self.items.len()), th.dim),
            ])),
            row(area, 1),
        );
        f.set_cursor_position(Position::new(
            (area.x + 2 + tw(&query) as u16).min(area.x + area.width.saturating_sub(1)),
            area.y + 1,
        ));
        self.hits.clear();
        let label_w = self
            .items
            .iter()
            .map(|i| tw(&i.label))
            .max()
            .unwrap_or(0)
            .min((area.width as usize * 2) / 3);
        for r in 0..self.rows as usize {
            let Some(&idx) = self.filtered.get(self.top + r) else { break };
            let it = &self.items[idx];
            let sel = self.top + r == self.cursor;
            let base = if sel { th.selected } else { th.option };
            let pad = label_w.saturating_sub(tw(&it.label));
            let mut spans = vec![
                Span::styled(format!("{} ", if sel { th.sym.pointer.as_str() } else { " " }), th.accent),
                Span::styled(format!(" {}{} ", it.label, " ".repeat(pad)), base),
            ];
            if !it.detail.is_empty() {
                spans.push(Span::styled(format!("  {}", it.detail), th.dim));
            }
            let rr = row(area, 2 + r as u16);
            self.hits.push((rr, self.top + r));
            f.render_widget(Paragraph::new(Line::from(spans)), rr);
        }
        if let Some(&idx) = self.filtered.get(self.cursor) {
            for (n, info) in self.items[idx].info.iter().take(self.info_rows as usize).enumerate() {
                let (sym, style) = match info.level {
                    Level::Ok => (&th.sym.check, th.ok),
                    Level::Info => (&th.sym.info, th.dim),
                    Level::Warn => (&th.sym.warn, th.warn),
                    Level::Bad => (&th.sym.cross, th.err),
                };
                f.render_widget(
                    Paragraph::new(Line::from(vec![
                        Span::styled(format!("{sym} "), style),
                        Span::styled(info.text.clone(), style),
                    ])),
                    row(area, 2 + self.rows + n as u16),
                );
            }
        }
    }

    fn on_key(&mut self, k: KeyEvent) -> Step<usize> {
        match k.code {
            KeyCode::Up => self.step(-1),
            KeyCode::Down => self.step(1),
            KeyCode::PageUp => self.step(-(self.rows as isize)),
            KeyCode::PageDown => self.step(self.rows as isize),
            KeyCode::Enter => {
                if let Some(&i) = self.filtered.get(self.cursor) {
                    return Step::Done(i);
                }
            }
            KeyCode::Backspace => {
                self.query.pop();
                self.refilter();
            }
            KeyCode::Char('u') if ctrl(&k) => {
                self.query.clear();
                self.refilter();
            }
            KeyCode::Char(c) if !ctrl(&k) => {
                self.query.push(c);
                self.refilter();
            }
            _ => {}
        }
        Step::Continue
    }

    fn on_mouse(&mut self, m: MouseEvent) -> Step<usize> {
        match m.kind {
            MouseEventKind::Down(MouseButton::Left) => {
                if let Some(pos) = hit(&self.hits, &m) {
                    if let Some(&i) = self.filtered.get(pos) {
                        return Step::Done(i);
                    }
                }
            }
            MouseEventKind::ScrollUp => self.step(-1),
            MouseEventKind::ScrollDown => self.step(1),
            _ => {}
        }
        Step::Continue
    }

    fn hint(&self) -> String {
        "type to filter   ↑↓ move   ↵ select   esc cancel".into()
    }

    fn answer_text(&self, out: &usize) -> String {
        self.items[*out].label.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::crossterm::event::KeyEventState;

    fn key(c: KeyCode) -> KeyEvent {
        KeyEvent { code: c, modifiers: KeyModifiers::NONE, kind: KeyEventKind::Press, state: KeyEventState::NONE }
    }

    fn bump_choices() -> Vec<Choice> {
        vec![Choice::new("small"), Choice::new("patch"), Choice::new("minor"), Choice::new("major")]
    }

    #[test]
    fn auto_hotkeys_are_unique_first_letters() {
        let s = Select::new("q", vec![Choice::new("patch"), Choice::new("production"), Choice::new("minor")], 0, true);
        let keys: Vec<_> = s.choices.iter().map(|c| c.key).collect();
        assert_eq!(keys, vec![Some('p'), Some('r'), Some('m')]);
    }

    #[test]
    fn arrows_wrap_and_enter_selects() {
        let mut s = Select::new("q", bump_choices(), 0, true);
        assert!(matches!(s.on_key(key(KeyCode::Left)), Step::Continue));
        assert_eq!(s.cursor, 3);
        s.on_key(key(KeyCode::Right));
        assert_eq!(s.cursor, 0);
        s.on_key(key(KeyCode::Right));
        assert!(matches!(s.on_key(key(KeyCode::Enter)), Step::Done(1)));
    }

    #[test]
    fn number_and_letter_hotkeys_select_instantly() {
        let mut s = Select::new("q", bump_choices(), 0, true);
        assert!(matches!(s.on_key(key(KeyCode::Char('3'))), Step::Done(2)));
        assert!(matches!(s.on_key(key(KeyCode::Char('M'))), Step::Done(2)));
        assert!(matches!(s.on_key(key(KeyCode::Char('s'))), Step::Done(0)));
    }

    #[test]
    fn layout_switches_to_vertical_when_narrow() {
        let mut s = Select::new("q", bump_choices(), 0, true);
        let wide = s.height(80);
        assert!(!s.vertical);
        let narrow = s.height(20);
        assert!(s.vertical);
        assert!(narrow > wide);
    }

    #[test]
    fn multi_toggles_and_returns_all_states() {
        let mut m = Multi::new("q", vec![Check::new("a", true), Check::new("b", false)]);
        m.on_key(key(KeyCode::Down));
        m.on_key(key(KeyCode::Char(' ')));
        match m.on_key(key(KeyCode::Enter)) {
            Step::Done(v) => assert_eq!(v, vec![true, true]),
            _ => panic!(),
        }
    }

    #[test]
    fn input_edits_validates_and_masks() {
        let opts = InputOpts {
            validate: Some(Box::new(|s: &str| if s.is_empty() { Some("required".into()) } else { None })),
            ..Default::default()
        };
        let mut i = Input::new("q", opts);
        assert!(matches!(i.on_key(key(KeyCode::Enter)), Step::Continue));
        assert_eq!(i.err.as_deref(), Some("required"));
        for c in "abc".chars() {
            i.on_key(key(KeyCode::Char(c)));
        }
        i.on_key(key(KeyCode::Left));
        i.on_key(key(KeyCode::Backspace));
        match i.on_key(key(KeyCode::Enter)) {
            Step::Done(v) => assert_eq!(v, "ac"),
            _ => panic!(),
        }
    }

    #[test]
    fn fuzzy_filters_and_returns_original_index() {
        let items = vec![FuzzyItem::new("alpha", ""), FuzzyItem::new("beta", ""), FuzzyItem::new("gamma", "")];
        let mut f = Fuzzy::new("q", items, 8, 0);
        for c in "gam".chars() {
            f.on_key(key(KeyCode::Char(c)));
        }
        assert_eq!(f.filtered, vec![2]);
        assert!(matches!(f.on_key(key(KeyCode::Enter)), Step::Done(2)));
    }
}
