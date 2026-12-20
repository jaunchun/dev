# Model fit warnings

A **finding** has a level (Ok, Info, Warn, Bad), a sentence and optionally a suggested replacement. They come from `fit::check(model, task, hardware, catalog, provider_problem)` ([[fit]]).

A **task** says what is being asked: how much context it needs, whether it needs vision, whether it wants coding skill, whether it is interactive-quick, whether it needs a strict format. Presets: `Task::commit(diff_chars)`, `Task::todo_plan(items)`, `Task::general()`.

Rules, in the order they run, are listed with their reasons in [[Main Idea]]. A **suggestion** is the best live (installed or listed by a reachable provider) model that fits the task: coding-tuned, 7B-16B preferred, local preferred, within 80 percent of your VRAM, big enough context, not a small vision model, not a reasoning model for quick tasks.

Where they appear: the model picker's detail lines ([[dev model]]), and the gate before any LLM command ([[model-gate]]): Info-only findings are silent, Warn and Bad stop to ask (interactive) or print to stderr (not interactive).
