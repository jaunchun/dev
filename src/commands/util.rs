//! Doc: docs/modules/commands.md
use crate::ctx::Ctx;
use crate::llm::fit::Finding;
use crate::ui::Level;

pub fn say(ctx: &Ctx, level: Level, text: &str) {
    let (sym, style) = match level {
        Level::Ok => (&ctx.theme.sym.check, ctx.theme.ok),
        Level::Info => (&ctx.theme.sym.info, ctx.theme.dim),
        Level::Warn => (&ctx.theme.sym.warn, ctx.theme.warn),
        Level::Bad => (&ctx.theme.sym.cross, ctx.theme.err),
    };
    println!("{} {}", ctx.paint(style, sym), text);
}

pub fn say_err(ctx: &Ctx, level: Level, text: &str) {
    let (sym, style) = match level {
        Level::Warn => (&ctx.theme.sym.warn, ctx.theme.warn),
        Level::Bad => (&ctx.theme.sym.cross, ctx.theme.err),
        _ => (&ctx.theme.sym.info, ctx.theme.dim),
    };
    eprintln!("{} {}", ctx.paint(style, sym), text);
}

pub fn print_findings(ctx: &Ctx, findings: &[Finding], to_stderr: bool) {
    for f in findings {
        let mut text = f.text.clone();
        if let Some(s) = &f.suggest {
            text.push_str(&format!(" (try {s})"));
        }
        if to_stderr {
            say_err(ctx, f.level, &text);
        } else {
            say(ctx, f.level, &text);
        }
    }
}

pub fn heading(ctx: &Ctx, text: &str) {
    println!("{}", ctx.paint(ctx.theme.question, text));
}

pub fn dim(ctx: &Ctx, text: &str) -> String {
    ctx.paint(ctx.theme.dim, text)
}

pub fn kilo(n: u32) -> String {
    if n >= 1_000_000 {
        format!("{}M", n / 1_000_000)
    } else if n >= 1000 {
        format!("{}k", n / 1000)
    } else {
        n.to_string()
    }
}
