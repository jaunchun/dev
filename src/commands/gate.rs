//! Doc: docs/modules/model-gate.md
use super::util::print_findings;
use crate::ctx::Ctx;
use crate::llm::catalog::{self, synthesize};
use crate::llm::fit::{self, Task};
use crate::llm::{hardware, providers, ModelRef};
use crate::ui::{self, Choice, Level};
use anyhow::Result;

pub fn run(ctx: &Ctx, model: &mut ModelRef, task: &Task) -> Result<()> {
    let cat = catalog::gather(&ctx.config, false);
    let hw = hardware::detect(&ctx.config);
    let resolved = providers::resolve(&ctx.config, &model.provider)?;
    let problem = cat.problem(&model.provider);
    let info = match cat.find(&model.spec()) {
        Some(m) => m.clone(),
        None => synthesize(&model.provider, &model.model, resolved.local, problem.is_some()),
    };
    let findings = fit::check(&info, task, &hw, &cat.models, problem);
    if fit::worst(&findings) <= Level::Info {
        return Ok(());
    }
    if !ctx.interactive {
        print_findings(ctx, &findings, true);
        return Ok(());
    }
    print_findings(ctx, &findings, false);
    let suggestion = findings.iter().find_map(|f| f.suggest.clone());
    let mut choices = vec![Choice::new("Continue anyway").key('c')];
    if let Some(s) = &suggestion {
        choices.push(Choice::new(format!("Use {s}")).key('u'));
    }
    choices.push(Choice::new("Cancel").key('x'));
    let default = if fit::worst(&findings) == Level::Bad && suggestion.is_some() { 1 } else { 0 };
    let idx = ui::select(ctx, &format!("{} may not suit {}", model.spec(), task.name), choices, default, None)?;
    match (suggestion, idx) {
        (_, 0) => Ok(()),
        (Some(s), 1) => {
            *model = ModelRef::parse(&s)?;
            Ok(())
        }
        _ => Err(crate::error::DevError::Cancelled.into()),
    }
}
