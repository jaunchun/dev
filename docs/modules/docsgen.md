# docsgen

`src/docsgen.rs`. The engine behind [[dev docs]]; it has no terminal code and talks to the model only through the `Asker` trait, so every step is tested with a fake.

| Piece | Job |
|---|---|
| `collect_sources(root, out_rel)` | files worth documenting (via [[zipper]]'s walker: `.gitignore` honoured), no lockfiles or minified files, under 200 KB, max 400 |
| `has_cli`, `facts` | detects a command line; the project facts block (name, version, description, languages, manifests, existing README start) |
| `Cache` | summaries by file path, content hash (SHA-256) and model; stored under `~/.dev/docs-cache/`; a different prompt version or model starts fresh |
| `summarize`, `build_entries` | one summary per file; tiny files cost no call; long files are summarised in parts |
| `reduce` | when the summaries do not fit: merge per directory with the model, then cut each entry to an equal share |
| `Note`, `note_system`, `synthesize` | the five notes and their instructions |
| `finalize` | strip a wrapping fence, add a title, repair links, add the marker line, refuse near-empty answers |
| `fix_wikilinks`, `wikilinks_to_md` | keep wikilinks that resolve (fixing capitalisation), turn others into plain text; README links become Markdown links |
| `Budgets` | how many tokens a file chunk and the digest may use, from the window and the model's calibration ([[tokens]]) |

Used by `src/commands/docs.rs`. Related: [[diffprep]] (shares `manifest_description` and `readme_head`).
