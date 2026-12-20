# fit

`src/llm/fit.rs`. `check(model, task, hardware, catalog, provider_problem)` returns findings; `suggest(...)` picks a replacement; `worst(findings)` gives the top level. Rules and reasons: [[Main Idea]], behaviour: [[Model Fit Warnings]]. Every rule has a unit test using the bundled table with chosen models marked installed and an 11.66 GB GPU. Thresholds worth knowing: spill warning above 92 percent of VRAM, "tight fit" above 75 percent, suggestions only below 80 percent; "small" means under 3B parameters; cost warning above 0.25 USD per run. Tune them here.
