//! Doc: docs/modules/ctx.md
use crate::config::Config;
use crate::ui::theme::Theme;
use anyhow::Result;
use std::io::IsTerminal;
use std::path::PathBuf;

pub struct Ctx {
    pub config: Config,
    pub theme: Theme,
    pub interactive: bool,
    pub cwd: PathBuf,
}

impl Ctx {
    pub fn load(no_color: bool) -> Result<Self> {
        let config = Config::load()?;
        crate::llm::http::configure(config.llm.retries);
        let mut theme = if no_color || std::env::var_os("NO_COLOR").is_some() {
            Theme::mono()
        } else {
            match Theme::load(&config.ui.theme) {
                Ok(t) => t,
                Err(e) => {
                    eprintln!("dev: theme '{}' failed to load, using the built-in default: {e:#}", config.ui.theme);
                    Theme::base()
                }
            }
        };
        if !crate::platform::unicode_ok_here() {
            theme.sym = crate::ui::theme::Symbols::ascii();
            theme.border_type = ratatui::widgets::BorderType::Plain;
        }
        let interactive = std::io::stdin().is_terminal() && std::io::stdout().is_terminal();
        let cwd = std::env::current_dir()?;
        Ok(Ctx { config, theme, interactive, cwd })
    }

    pub fn color(&self) -> bool {
        crate::ui::ansi::color_enabled() && !self.theme.plain
    }

    pub fn paint(&self, style: ratatui::style::Style, text: &str) -> String {
        crate::ui::ansi::paint(style, text, self.color())
    }
}
