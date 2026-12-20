# integration-pil

`src/integrations/pil.rs`. `is_pil_project(root)` (a `.pil` folder), `installed()` (`pil` on PATH), `usable(root, enabled)` (all three: config switch, folder, binary), `status(root)` (captures `pil status`), `push(root)` and `init(root)` (run with the terminal attached). Assumptions: [[pil contract]]. Used by [[dev ship]], [[dev status]], [[dev new]].
