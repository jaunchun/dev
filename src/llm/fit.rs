//! Doc: docs/modules/fit.md
use super::catalog::ModelInfo;
use super::hardware::Hardware;
use crate::ui::Level;

#[derive(Debug, Clone)]
pub struct Task {
    pub name: &'static str,
    pub ctx_needed: u32,
    pub needs_vision: bool,
    pub wants_coding: bool,
    pub quick: bool,
    pub strict_format: bool,
    pub est_in: u32,
    pub est_out: u32,
}

impl Task {
    /// `prompt_tokens` is the (calibrated) token estimate of everything sent: instructions plus changes.
    pub fn commit(prompt_tokens: u32) -> Task {
        Task { name: "commit messages", ctx_needed: prompt_tokens + 500, needs_vision: false, wants_coding: true, quick: true, strict_format: true, est_in: prompt_tokens, est_out: 120 }
    }

    /// Documentation runs: long context, quality over speed, so reasoning models are fine.
    pub fn docs(prompt_tokens: u32) -> Task {
        Task { name: "writing docs", ctx_needed: prompt_tokens + 1500, needs_vision: false, wants_coding: true, quick: false, strict_format: false, est_in: prompt_tokens, est_out: 3000 }
    }

    pub fn todo_plan(items: usize) -> Task {
        let t = (items as u32) * 40 + 600;
        Task { name: "ranking TODOs", ctx_needed: t + 1000, needs_vision: false, wants_coding: true, quick: false, strict_format: false, est_in: t, est_out: 600 }
    }

    pub fn general() -> Task {
        Task { name: "dev's everyday tasks", ctx_needed: 8000, needs_vision: false, wants_coding: true, quick: true, strict_format: true, est_in: 4000, est_out: 300 }
    }
}

#[derive(Debug, Clone)]
pub struct Finding {
    pub level: Level,
    pub text: String,
    pub suggest: Option<String>,
}

fn f(level: Level, text: impl Into<String>) -> Finding {
    Finding { level, text: text.into(), suggest: None }
}

pub fn worst(findings: &[Finding]) -> Level {
    findings.iter().map(|x| x.level).max().unwrap_or(Level::Ok)
}

pub fn check(m: &ModelInfo, task: &Task, hw: &Hardware, catalog: &[ModelInfo], provider_problem: Option<String>) -> Vec<Finding> {
    let mut out = Vec::new();
    let alt = || suggest(m, task, hw, catalog);

    if let Some(p) = provider_problem {
        out.push(f(Level::Bad, format!("{}: {p}", m.provider)));
    } else if !m.live {
        out.push(f(Level::Warn, m.note.clone().unwrap_or_else(|| "not confirmed available on this provider right now".into())));
    }

    if let (true, Some(vram), Some(size)) = (m.local, hw.vram_gb, m.size_gb) {
        if size > vram * 0.92 {
            out.push(Finding {
                level: Level::Bad,
                text: format!("needs about {size:.1} GB but your GPU has {vram:.1} GB: it will spill to CPU and crawl"),
                suggest: alt(),
            });
        } else if size > vram * 0.75 {
            out.push(f(Level::Warn, format!("tight fit ({size:.1} of {vram:.1} GB): little room left for long context")));
        }
    }

    if let Some(ctx) = m.ctx {
        if ctx < task.ctx_needed {
            out.push(Finding {
                level: Level::Bad,
                text: format!("context {ctx} tokens is below the ~{} this task needs", task.ctx_needed),
                suggest: alt(),
            });
        } else if ctx < 8192 {
            out.push(f(Level::Warn, format!("context of {ctx} tokens is small; dev works best with 8k or more")));
        }
    }

    if task.needs_vision && !m.has("vision") {
        out.push(Finding { level: Level::Bad, text: "this task needs images but the model has no vision".into(), suggest: alt() });
    }

    if m.has("vision") && !m.has("coding") && m.params_b.map_or(false, |p| p < 5.0) && !task.needs_vision {
        out.push(Finding {
            level: Level::Warn,
            text: "small vision model: built for reading images, weak at code and strict output. Use it only as the image helper".into(),
            suggest: alt(),
        });
    }

    if m.params_b.map_or(false, |p| p < 3.0) && task.strict_format && !m.has("vision") {
        out.push(Finding {
            level: Level::Warn,
            text: format!("under 3B parameters often breaks strict formats like Conventional Commits ({})", task.name),
            suggest: alt(),
        });
    }

    if m.has("reasoning") && task.quick {
        out.push(Finding {
            level: Level::Warn,
            text: format!("reasoning models think for a long time first: slow and wordy for {}", task.name),
            suggest: alt(),
        });
    }

    if task.wants_coding && m.local && !m.has("coding") && !m.has("vision") && m.params_b.map_or(false, |p| p < 14.0) {
        out.push(f(Level::Info, "general-purpose model; a coding-tuned one usually writes better commits and plans"));
    }

    if let (Some(pi), Some(po)) = (m.price_in, m.price_out) {
        let cost = task.est_in as f64 / 1e6 * pi + task.est_out as f64 / 1e6 * po;
        if cost > 0.25 {
            out.push(f(Level::Warn, format!("this run would cost about ${cost:.2} at list price")));
        }
    }

    if !m.local {
        out.push(f(Level::Info, format!("cloud model: your diff goes to {} (dev strips secrets first)", m.provider)));
    }

    if worst(&out) <= Level::Info {
        out.insert(0, f(Level::Ok, format!("good fit for {}", task.name)));
    }
    out
}

fn score(c: &ModelInfo, task: &Task, hw: &Hardware) -> Option<i32> {
    if !c.live {
        return None;
    }
    if task.needs_vision != c.has("vision") && task.needs_vision {
        return None;
    }
    if c.has("vision") && !c.has("coding") && c.params_b.map_or(false, |p| p < 5.0) && !task.needs_vision {
        return None;
    }
    if let (true, Some(v), Some(sz)) = (c.local, hw.vram_gb, c.size_gb) {
        if sz > v * 0.8 {
            return None;
        }
    }
    if let Some(ctx) = c.ctx {
        if ctx < task.ctx_needed {
            return None;
        }
    }
    let mut s = 0;
    if c.has("coding") {
        s += 30;
    }
    if c.has("reasoning") && task.quick {
        s -= 40;
    }
    if c.local {
        s += 15;
    }
    s += match c.params_b {
        Some(p) if (7.0..=16.0).contains(&p) => 25,
        Some(p) if p > 16.0 => 15,
        Some(p) if p >= 3.0 => 10,
        Some(_) => -20,
        None => 0,
    };
    if task.quick && c.has("fast") {
        s += 8;
    }
    if task.strict_format && c.params_b.map_or(false, |p| p < 3.0) {
        s -= 30;
    }
    Some(s)
}

pub fn suggest(current: &ModelInfo, task: &Task, hw: &Hardware, catalog: &[ModelInfo]) -> Option<String> {
    catalog
        .iter()
        .filter(|c| c.spec() != current.spec())
        .filter_map(|c| score(c, task, hw).map(|s| (s, c)))
        .max_by_key(|(s, _)| *s)
        .map(|(_, c)| c.spec())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::llm::catalog::bundled;

    fn catalog_with_installed(ids: &[&str]) -> Vec<ModelInfo> {
        let mut c = bundled();
        for m in &mut c {
            m.local = m.provider == "ollama";
            m.live = m.provider == "ollama" && ids.contains(&m.id.as_str());
        }
        c
    }

    fn pick<'a>(c: &'a [ModelInfo], id: &str) -> &'a ModelInfo {
        c.iter().find(|m| m.id == id).unwrap()
    }

    const GPU12: Hardware = Hardware { vram_gb: Some(11.66) };

    #[test]
    fn a_model_bigger_than_vram_is_bad_and_gets_a_suggestion() {
        let c = catalog_with_installed(&["qwen2.5-coder:32b", "qwen2.5-coder:7b"]);
        let found = check(pick(&c, "qwen2.5-coder:32b"), &Task::commit(2000), &GPU12, &c, None);
        let bad = found.iter().find(|x| x.level == Level::Bad).expect("should be bad");
        assert!(bad.text.contains("spill"));
        assert_eq!(bad.suggest.as_deref(), Some("ollama/qwen2.5-coder:7b"));
    }

    #[test]
    fn the_default_coder_model_fits_a_12gb_card() {
        let c = catalog_with_installed(&["qwen2.5-coder:7b"]);
        let found = check(pick(&c, "qwen2.5-coder:7b"), &Task::commit(2000), &GPU12, &c, None);
        assert_eq!(worst(&found), Level::Ok, "{found:?}");
    }

    #[test]
    fn small_vision_models_are_flagged_for_text_work() {
        let c = catalog_with_installed(&["qwen3-vl:2b", "qwen2.5-coder:7b"]);
        let found = check(pick(&c, "qwen3-vl:2b"), &Task::commit(3000), &GPU12, &c, None);
        assert!(found.iter().any(|x| x.level == Level::Warn && x.text.contains("vision")));
    }

    #[test]
    fn reasoning_models_are_flagged_for_quick_tasks_only() {
        let c = catalog_with_installed(&["deepseek-r1:14b", "qwen2.5-coder:7b"]);
        let quick = check(pick(&c, "deepseek-r1:14b"), &Task::commit(3000), &GPU12, &c, None);
        assert!(quick.iter().any(|x| x.text.contains("think")));
        let slow = check(pick(&c, "deepseek-r1:14b"), &Task::todo_plan(20), &GPU12, &c, None);
        assert!(!slow.iter().any(|x| x.text.contains("think")));
    }

    #[test]
    fn tiny_models_are_flagged_for_strict_formats() {
        let c = catalog_with_installed(&["qwen2.5-coder:1.5b", "qwen2.5-coder:7b"]);
        let found = check(pick(&c, "qwen2.5-coder:1.5b"), &Task::commit(3000), &GPU12, &c, None);
        assert!(found.iter().any(|x| x.text.contains("3B")));
    }

    #[test]
    fn short_context_is_bad_for_a_huge_diff() {
        let mut c = catalog_with_installed(&["qwen2.5-coder:7b"]);
        c.iter_mut().find(|m| m.id == "qwen2.5-coder:7b").unwrap().ctx = Some(4096);
        let found = check(pick(&c, "qwen2.5-coder:7b"), &Task::commit(60_000), &GPU12, &c, None);
        assert!(found.iter().any(|x| x.level == Level::Bad && x.text.contains("context")));
    }

    #[test]
    fn cloud_models_say_where_the_diff_goes_and_unconfigured_ones_are_bad() {
        let mut c = bundled();
        for m in &mut c {
            m.live = true;
        }
        let g = pick(&c, "gpt-4.1-mini");
        let found = check(g, &Task::commit(3000), &GPU12, &c, None);
        assert!(found.iter().any(|x| x.text.contains("goes to openai")));
        let bad = check(g, &Task::commit(3000), &GPU12, &c, Some("no API key".into()));
        assert!(bad.iter().any(|x| x.level == Level::Bad));
    }

    #[test]
    fn suggestions_never_pick_uninstalled_models() {
        let c = catalog_with_installed(&["qwen2.5-coder:32b"]);
        assert_eq!(suggest(pick(&c, "qwen2.5-coder:32b"), &Task::commit(3000), &GPU12, &c), None);
    }
}
