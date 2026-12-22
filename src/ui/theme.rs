//! Doc: docs/modules/ui-theme.md
use crate::config;
use anyhow::{anyhow, bail, Result};
use mlua::{HookTriggers, Lua, LuaOptions, StdLib, Table, Value, VmState};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use ratatui::style::{Color, Modifier, Style};
use ratatui::widgets::BorderType;
use std::fs;
use std::path::PathBuf;

pub const BUILTIN: &[(&str, &str)] = &[
    ("default", include_str!("../../themes/default.lua")),
    ("midnight", include_str!("../../themes/midnight.lua")),
    ("light", include_str!("../../themes/light.lua")),
    ("mono", include_str!("../../themes/mono.lua")),
];

#[derive(Debug, Clone)]
pub struct Symbols {
    pub check: String,
    pub cross: String,
    pub pointer: String,
    pub star: String,
    pub checked: String,
    pub unchecked: String,
    pub sep: String,
    pub warn: String,
    pub info: String,
    pub bar_added: String,
    pub bar_deleted: String,
    pub bar_empty: String,
}

impl Symbols {
    /// Plain-ASCII symbols for terminals that cannot draw Unicode (the Linux console, a C locale).
    pub fn ascii() -> Symbols {
        let s = |t: &str| t.to_string();
        Symbols { check: s("+"), cross: s("x"), pointer: s(">"), star: s("*"), checked: s("[x]"), unchecked: s("[ ]"), sep: s("|"), warn: s("!"), info: s("-"), bar_added: s("+"), bar_deleted: s("-"), bar_empty: s(".") }
    }
}

#[derive(Debug, Clone)]
pub struct Theme {
    pub name: String,
    pub plain: bool,
    pub border_type: BorderType,
    pub border: Style,
    pub question: Style,
    pub option: Style,
    pub selected: Style,
    pub number: Style,
    pub dim: Style,
    pub accent: Style,
    pub ok: Style,
    pub warn: Style,
    pub err: Style,
    pub added: Style,
    pub deleted: Style,
    pub hint: Style,
    pub badge: Style,
    pub sym: Symbols,
}

fn fg(c: Color) -> Style {
    Style::default().fg(c)
}

impl Theme {
    pub fn base() -> Self {
        let g = Color::Rgb(0x8a, 0x8a, 0x8a);
        Theme {
            name: "default".into(),
            plain: false,
            border_type: BorderType::Rounded,
            border: fg(g),
            question: fg(Color::White).add_modifier(Modifier::BOLD),
            option: fg(Color::Rgb(0xc8, 0xc8, 0xc8)),
            selected: Style::default()
                .fg(Color::Rgb(0x10, 0x10, 0x10))
                .bg(Color::Rgb(0xe6, 0xe6, 0xe6))
                .add_modifier(Modifier::BOLD),
            number: fg(Color::Rgb(0x7a, 0x7a, 0x7a)),
            dim: fg(g),
            accent: fg(Color::Rgb(0x5f, 0xaf, 0xff)),
            ok: fg(Color::Rgb(0x5f, 0xd7, 0x5f)),
            warn: fg(Color::Rgb(0xff, 0xaf, 0x00)),
            err: fg(Color::Rgb(0xff, 0x5f, 0x5f)),
            added: fg(Color::Rgb(0x5f, 0xd7, 0x5f)),
            deleted: fg(Color::Rgb(0xff, 0x5f, 0x5f)),
            hint: fg(Color::Rgb(0x9a, 0x9a, 0x9a)),
            badge: fg(Color::Rgb(0xff, 0xd7, 0x5f)).add_modifier(Modifier::BOLD),
            sym: Symbols {
                check: "✔".into(),
                cross: "✖".into(),
                pointer: "❯".into(),
                star: "★".into(),
                checked: "[x]".into(),
                unchecked: "[ ]".into(),
                sep: "│".into(),
                warn: "▲".into(),
                info: "•".into(),
                bar_added: "■".into(),
                bar_deleted: "■".into(),
                bar_empty: "■".into(),
            },
        }
    }

    pub fn mono() -> Self {
        let mut t = Self::base();
        t.plain = true;
        t.border_type = BorderType::Plain;
        for s in [
            &mut t.border, &mut t.option, &mut t.number, &mut t.dim, &mut t.accent, &mut t.ok,
            &mut t.warn, &mut t.err, &mut t.added, &mut t.deleted, &mut t.hint, &mut t.badge,
        ] {
            *s = Style::default();
        }
        t.question = Style::default().add_modifier(Modifier::BOLD);
        t.selected = Style::default().add_modifier(Modifier::REVERSED | Modifier::BOLD);
        t
    }

    pub fn from_lua(source: &str, chunk: &str) -> Result<Theme> {
        Theme::from_lua_at(source, chunk, chrono::Local::now().naive_local())
    }

    /// Like `from_lua`, but with the clock fixed to `now` (themes can read the time; tests need it steady).
    pub fn from_lua_at(source: &str, chunk: &str, now: chrono::NaiveDateTime) -> Result<Theme> {
        use chrono::{Datelike, Timelike};
        let lua = Lua::new_with(StdLib::STRING | StdLib::TABLE | StdLib::MATH, LuaOptions::default()).map_err(lua_err)?;
        let globals = lua.globals();
        for forbidden in ["dofile", "loadfile", "load", "loadstring", "print", "require", "collectgarbage"] {
            globals.set(forbidden, Value::Nil).map_err(lua_err)?;
        }
        lua.set_memory_limit(64 * 1024 * 1024).map_err(lua_err)?;
        let ticks = Arc::new(AtomicUsize::new(0));
        let seen = ticks.clone();
        lua.set_hook(HookTriggers::new().every_nth_instruction(10_000), move |_lua, _debug| {
            if seen.fetch_add(1, Ordering::Relaxed) > 500 {
                Err(mlua::Error::runtime("the theme ran for too long (more than about 5 million steps)"))
            } else {
                Ok(VmState::Continue)
            }
        });
        globals
            .set(
                "rgb",
                lua.create_function(|_, (r, g, b): (u8, u8, u8)| Ok(format!("#{r:02x}{g:02x}{b:02x}")))
                    .map_err(lua_err)?,
            )
            .map_err(lua_err)?;
        let env = lua.create_table().map_err(lua_err)?;
        let (w, h) = ratatui::crossterm::terminal::size().unwrap_or((80, 24));
        env.set("width", w).map_err(lua_err)?;
        env.set("height", h).map_err(lua_err)?;
        env.set("os", std::env::consts::OS).map_err(lua_err)?;
        env.set("dev_version", env!("CARGO_PKG_VERSION")).map_err(lua_err)?;
        env.set("hour", now.hour()).map_err(lua_err)?;
        env.set("minute", now.minute()).map_err(lua_err)?;
        env.set("weekday", now.weekday().number_from_monday()).map_err(lua_err)?;
        env.set("day", now.day()).map_err(lua_err)?;
        env.set("month", now.month()).map_err(lua_err)?;
        env.set("year", now.year()).map_err(lua_err)?;
        env.set("time_of_day", time_of_day(now.hour())).map_err(lua_err)?;
        globals
            .set(
                "mix",
                lua.create_function(|_, (a, b, t): (String, String, f64)| mix_colors(&a, &b, t).ok_or_else(|| mlua::Error::runtime("mix(a, b, t) needs two \"#rrggbb\" colours and a number t from 0 to 1")))
                    .map_err(lua_err)?,
            )
            .map_err(lua_err)?;
        globals.set("env", env.clone()).map_err(lua_err)?;

        let value: Value = lua.load(source).set_name(chunk).eval().map_err(lua_err)?;
        let value = match value {
            Value::Function(f) => f.call::<Value>(env.clone()).map_err(lua_err)?,
            other => other,
        };
        let table = match value {
            Value::Table(t) => t,
            _ => bail!("{chunk}: the theme file must return a table (or a function returning one)"),
        };
        run_hooks(&table, &env, chunk)?;
        let mut theme = Theme::base();
        apply(&mut theme, &table, chunk)?;
        Ok(theme)
    }

    pub fn load(name: &str) -> Result<Theme> {
        if let Some(path) = user_theme_path(name) {
            let src = fs::read_to_string(&path)?;
            let mut t = Theme::from_lua(&src, &path.display().to_string())?;
            if t.name == "default" && name != "default" {
                t.name = name.to_string();
            }
            return Ok(t);
        }
        for (n, src) in BUILTIN {
            if *n == name {
                return Theme::from_lua(src, &format!("builtin:{n}"));
            }
        }
        bail!("theme '{name}' not found (try `dev theme list`)")
    }
}

pub fn themes_dir() -> PathBuf {
    config::data_dir().join("themes")
}

pub fn user_theme_path(name: &str) -> Option<PathBuf> {
    let p = themes_dir().join(format!("{name}.lua"));
    p.exists().then_some(p)
}

pub fn list() -> Vec<(String, bool)> {
    let mut out: Vec<(String, bool)> = BUILTIN.iter().map(|(n, _)| (n.to_string(), false)).collect();
    if let Ok(rd) = fs::read_dir(themes_dir()) {
        for e in rd.flatten() {
            let p = e.path();
            if p.extension().and_then(|s| s.to_str()) == Some("lua") {
                if let Some(stem) = p.file_stem().and_then(|s| s.to_str()) {
                    match out.iter_mut().find(|(n, _)| n == stem) {
                        Some(existing) => existing.1 = true,
                        None => out.push((stem.to_string(), true)),
                    }
                }
            }
        }
    }
    out
}

pub fn time_of_day(hour: u32) -> &'static str {
    match hour {
        5..=10 => "morning",
        11..=16 => "day",
        17..=21 => "evening",
        _ => "night",
    }
}

/// Blend two `#rrggbb` colours: `t = 0` gives `a`, `t = 1` gives `b`.
pub fn mix_colors(a: &str, b: &str, t: f64) -> Option<String> {
    let hex = |s: &str| -> Option<[f64; 3]> {
        let s = s.strip_prefix('#')?;
        if s.len() != 6 {
            return None;
        }
        let n = u32::from_str_radix(s, 16).ok()?;
        Some([((n >> 16) & 255) as f64, ((n >> 8) & 255) as f64, (n & 255) as f64])
    };
    let (a, b) = (hex(a)?, hex(b)?);
    let t = t.clamp(0.0, 1.0);
    let c = |i: usize| (a[i] + (b[i] - a[i]) * t).round() as u8;
    Some(format!("#{:02x}{:02x}{:02x}", c(0), c(1), c(2)))
}

/// `hooks = { accent = function(env) ... end }`: each hook is called with `env` and its result replaces the
/// plain value of the same key. A hook that returns nothing keeps the plain value.
fn run_hooks(table: &Table, env: &Table, chunk: &str) -> Result<()> {
    let hooks: Value = table.get("hooks").map_err(lua_err)?;
    let hooks = match hooks {
        Value::Nil => return Ok(()),
        Value::Table(h) => h,
        _ => bail!("{chunk}: 'hooks' must be a table of functions, like hooks = {{ accent = function(env) ... end }}"),
    };
    let valid = |k: &str| STYLE_KEYS.contains(&k) || matches!(k, "border_type" | "symbols" | "name");
    for pair in hooks.pairs::<String, Value>() {
        let (key, f) = pair.map_err(lua_err)?;
        if !valid(&key) {
            bail!("{chunk}: hooks.{key} is not a theme key (hooks can set: {}, border_type, symbols, name)", STYLE_KEYS.join(", "));
        }
        let Value::Function(f) = f else { bail!("{chunk}: hooks.{key} must be a function taking env") };
        let result: Value = f.call(env.clone()).map_err(|e| anyhow!("{chunk}: hook '{key}' failed: {e}"))?;
        if !matches!(result, Value::Nil) {
            table.set(key.as_str(), result).map_err(lua_err)?;
        }
    }
    table.set("hooks", Value::Nil).map_err(lua_err)?;
    Ok(())
}

fn lua_err(e: mlua::Error) -> anyhow::Error {
    anyhow!("{e}")
}

const STYLE_KEYS: &[&str] = &[
    "border", "question", "option", "selected", "number", "dim", "accent", "ok", "warn", "err",
    "added", "deleted", "hint", "badge",
];

fn apply(theme: &mut Theme, t: &Table, chunk: &str) -> Result<()> {
    for pair in t.clone().pairs::<String, Value>() {
        let (key, value) = pair.map_err(lua_err)?;
        match key.as_str() {
            "name" => {
                if let Value::String(s) = value {
                    theme.name = s.to_string_lossy().to_string();
                }
            }
            "border_type" => {
                let s = as_string(&value, &key, chunk)?;
                theme.border_type = match s.as_str() {
                    "plain" => BorderType::Plain,
                    "rounded" => BorderType::Rounded,
                    "double" => BorderType::Double,
                    "thick" => BorderType::Thick,
                    other => bail!("{chunk}: border_type '{other}' is not one of plain, rounded, double, thick"),
                };
            }
            "symbols" => match value {
                Value::Table(sym) => apply_symbols(&mut theme.sym, &sym, chunk)?,
                _ => bail!("{chunk}: 'symbols' must be a table"),
            },
            k if STYLE_KEYS.contains(&k) => {
                let style = style_from(&value, k, chunk)?;
                match k {
                    "border" => theme.border = style,
                    "question" => theme.question = style,
                    "option" => theme.option = style,
                    "selected" => theme.selected = style,
                    "number" => theme.number = style,
                    "dim" => theme.dim = style,
                    "accent" => theme.accent = style,
                    "ok" => theme.ok = style,
                    "warn" => theme.warn = style,
                    "err" => theme.err = style,
                    "added" => theme.added = style,
                    "deleted" => theme.deleted = style,
                    "hint" => theme.hint = style,
                    _ => theme.badge = style,
                }
            }
            other => eprintln!("dev: {chunk}: unknown theme key '{other}' (ignored)"),
        }
    }
    Ok(())
}

fn apply_symbols(sym: &mut Symbols, t: &Table, chunk: &str) -> Result<()> {
    for pair in t.clone().pairs::<String, Value>() {
        let (key, value) = pair.map_err(lua_err)?;
        let s = as_string(&value, &format!("symbols.{key}"), chunk)?;
        match key.as_str() {
            "check" => sym.check = s,
            "cross" => sym.cross = s,
            "pointer" => sym.pointer = s,
            "star" => sym.star = s,
            "checked" => sym.checked = s,
            "unchecked" => sym.unchecked = s,
            "sep" => sym.sep = s,
            "warn" => sym.warn = s,
            "info" => sym.info = s,
            "bar_added" => sym.bar_added = s,
            "bar_deleted" => sym.bar_deleted = s,
            "bar_empty" => sym.bar_empty = s,
            other => eprintln!("dev: {chunk}: unknown symbol '{other}' (ignored)"),
        }
    }
    Ok(())
}

fn as_string(v: &Value, key: &str, chunk: &str) -> Result<String> {
    match v {
        Value::String(s) => Ok(s.to_string_lossy().to_string()),
        _ => bail!("{chunk}: '{key}' must be a string"),
    }
}

fn style_from(v: &Value, key: &str, chunk: &str) -> Result<Style> {
    match v {
        Value::String(s) => {
            let text = s.to_string_lossy().to_string();
            let color = parse_color(&text).ok_or_else(|| anyhow!("{chunk}: '{key}' has an invalid colour '{text}'"))?;
            Ok(fg(color))
        }
        Value::Integer(n) => Ok(fg(Color::Indexed(*n as u8))),
        Value::Table(t) => {
            let mut style = Style::default();
            for (field, modifier) in [
                ("bold", Modifier::BOLD),
                ("italic", Modifier::ITALIC),
                ("underline", Modifier::UNDERLINED),
                ("dim", Modifier::DIM),
                ("reverse", Modifier::REVERSED),
            ] {
                if t.get::<Option<bool>>(field).map_err(lua_err)?.unwrap_or(false) {
                    style = style.add_modifier(modifier);
                }
            }
            for (field, is_fg) in [("fg", true), ("bg", false)] {
                if let Some(text) = t.get::<Option<String>>(field).map_err(lua_err)? {
                    let c = parse_color(&text)
                        .ok_or_else(|| anyhow!("{chunk}: '{key}.{field}' has an invalid colour '{text}'"))?;
                    style = if is_fg { style.fg(c) } else { style.bg(c) };
                }
            }
            Ok(style)
        }
        _ => bail!("{chunk}: '{key}' must be a colour string or a style table"),
    }
}

pub fn parse_color(s: &str) -> Option<Color> {
    let s = s.trim().to_lowercase();
    if let Some(hex) = s.strip_prefix('#') {
        let h = |i: usize, n: usize| u8::from_str_radix(&hex[i..i + n], 16).ok();
        return match hex.len() {
            6 => Some(Color::Rgb(h(0, 2)?, h(2, 2)?, h(4, 2)?)),
            3 => Some(Color::Rgb(h(0, 1)? * 17, h(1, 1)? * 17, h(2, 1)? * 17)),
            _ => None,
        };
    }
    Some(match s.as_str() {
        "reset" | "default" => Color::Reset,
        "black" => Color::Black,
        "red" => Color::Red,
        "green" => Color::Green,
        "yellow" => Color::Yellow,
        "blue" => Color::Blue,
        "magenta" => Color::Magenta,
        "cyan" => Color::Cyan,
        "gray" | "grey" => Color::Gray,
        "darkgray" | "darkgrey" => Color::DarkGray,
        "lightred" => Color::LightRed,
        "lightgreen" => Color::LightGreen,
        "lightyellow" => Color::LightYellow,
        "lightblue" => Color::LightBlue,
        "lightmagenta" => Color::LightMagenta,
        "lightcyan" => Color::LightCyan,
        "white" => Color::White,
        other => return other.parse::<u8>().ok().map(Color::Indexed),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_builtin_theme_parses() {
        for (name, src) in BUILTIN {
            Theme::from_lua(src, name).unwrap_or_else(|e| panic!("{name}: {e}"));
        }
    }

    #[test]
    fn partial_theme_overrides_only_given_keys() {
        let t = Theme::from_lua(r##"return { accent = "#ff0000", border_type = "double" }"##, "t").unwrap();
        assert_eq!(t.accent.fg, Some(Color::Rgb(255, 0, 0)));
        assert_eq!(t.border_type, BorderType::Double);
        assert_eq!(t.ok.fg, Theme::base().ok.fg);
    }

    #[test]
    fn function_form_receives_env() {
        let t = Theme::from_lua(r##"return function(e) return { accent = e.width > 0 and "#00ff00" or "#ff0000" } end"##, "t").unwrap();
        assert_eq!(t.accent.fg, Some(Color::Rgb(0, 255, 0)));
    }

    #[test]
    fn bad_colour_names_the_key() {
        let err = Theme::from_lua(r#"return { ok = "nope" }"#, "my.lua").unwrap_err().to_string();
        assert!(err.contains("my.lua") && err.contains("'ok'"), "{err}");
    }

    #[test]
    fn lua_cannot_touch_the_system() {
        assert!(Theme::from_lua(r#"return { name = os.getenv("HOME") }"#, "t").is_err());
        assert!(Theme::from_lua(r#"io.open("x"); return {}"#, "t").is_err());
    }

    #[test]
    fn lua_cannot_read_files_or_load_code() {
        for call in ["dofile('x')", "loadfile('x')", "load('return 1')()", "require('os')", "print('hi')"] {
            let src = format!("{call}\nreturn {{}}");
            assert!(Theme::from_lua(&src, "t").is_err(), "{call} should not be available");
        }
    }

    #[test]
    fn a_theme_that_loops_forever_is_stopped() {
        let start = std::time::Instant::now();
        let err = Theme::from_lua("while true do end return {}", "t").unwrap_err().to_string();
        assert!(err.contains("too long"), "{err}");
        assert!(start.elapsed().as_secs() < 5);
    }

    #[test]
    fn a_theme_that_eats_memory_is_stopped() {
        assert!(Theme::from_lua("local s = string.rep('x', 1024*1024*512) return {}", "t").is_err());
    }

    #[test]
    fn colours_parse() {
        assert_eq!(parse_color("#fff"), Some(Color::Rgb(255, 255, 255)));
        assert_eq!(parse_color("42"), Some(Color::Indexed(42)));
        assert_eq!(parse_color("Gray"), Some(Color::Gray));
        assert_eq!(parse_color("#12"), None);
    }

    fn at(hour: u32) -> chrono::NaiveDateTime {
        chrono::NaiveDate::from_ymd_opt(2026, 12, 21).unwrap().and_hms_opt(hour, 30, 0).unwrap()
    }

    #[test]
    fn env_carries_the_clock() {
        let src = r##"return function(e) return { name = e.time_of_day .. e.hour .. ":" .. e.minute .. "/" .. e.weekday .. "/" .. e.month } end"##;
        assert_eq!(Theme::from_lua_at(src, "t", at(7)).unwrap().name, "morning7:30/1/12");
        assert_eq!(Theme::from_lua_at(src, "t", at(23)).unwrap().name.split(':').next().unwrap(), "night23");
    }

    #[test]
    fn a_hook_picks_colours_from_the_time_of_day() {
        let src = r##"
          return {
            accent = "#ffffff",
            hooks = {
              accent = function(env)
                if env.time_of_day == "night" then return "#112233" end
                if env.time_of_day == "morning" then return mix("#000000", "#ffffff", 0.5) end
              end,
              border_type = function(env) return env.hour >= 20 and "double" or "plain" end,
            },
          }"##;
        let night = Theme::from_lua_at(src, "t", at(23)).unwrap();
        assert_eq!(night.accent.fg, Some(ratatui::style::Color::Rgb(0x11, 0x22, 0x33)));
        assert_eq!(night.border_type, BorderType::Double);
        let morning = Theme::from_lua_at(src, "t", at(8)).unwrap();
        assert_eq!(morning.accent.fg, Some(ratatui::style::Color::Rgb(128, 128, 128)));
        assert_eq!(morning.border_type, BorderType::Plain);
        let noon = Theme::from_lua_at(src, "t", at(13)).unwrap();
        assert_eq!(noon.accent.fg, Some(ratatui::style::Color::Rgb(255, 255, 255)), "a hook that returns nothing keeps the plain value");
    }

    #[test]
    fn bad_hooks_name_the_hook() {
        let e = Theme::from_lua_at(r#"return { hooks = { accnt = function() end } }"#, "my.lua", at(1)).unwrap_err().to_string();
        assert!(e.contains("my.lua") && e.contains("hooks.accnt is not a theme key"), "{e}");
        let e = Theme::from_lua_at(r##"return { hooks = { accent = "#fff" } }"##, "my.lua", at(1)).unwrap_err().to_string();
        assert!(e.contains("hooks.accent must be a function"), "{e}");
        let e = Theme::from_lua_at(r#"return { hooks = { accent = function(env) return env.nope.x end } }"#, "my.lua", at(1)).unwrap_err().to_string();
        assert!(e.contains("hook 'accent' failed"), "{e}");
        assert!(Theme::from_lua_at(r#"return { hooks = 5 }"#, "my.lua", at(1)).is_err());
        let e = Theme::from_lua_at(r#"return { hooks = { accent = function() return "banana" end } }"#, "my.lua", at(1)).unwrap_err().to_string();
        assert!(e.contains("'accent'") && e.contains("banana"), "a hook's bad colour is reported like any other: {e}");
    }

    #[test]
    fn hooks_stay_inside_the_sandbox() {
        assert!(Theme::from_lua_at(r#"return { hooks = { name = function() return os.getenv("HOME") end } }"#, "t", at(1)).is_err());
        assert!(Theme::from_lua_at("return { hooks = { name = function() while true do end end } }", "t", at(1)).is_err());
    }

    #[test]
    fn mixing_colours() {
        assert_eq!(mix_colors("#000000", "#ffffff", 0.5).as_deref(), Some("#808080"));
        assert_eq!(mix_colors("#ff0000", "#0000ff", 0.0).as_deref(), Some("#ff0000"));
        assert_eq!(mix_colors("#ff0000", "#0000ff", 7.0).as_deref(), Some("#0000ff"));
        assert_eq!(mix_colors("red", "#0000ff", 0.5), None);
    }
}
