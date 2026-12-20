# zipper

`src/zipper.rs`. `collect(root, out_file)` walks the project with the `ignore` crate (so `.gitignore` applies even outside a git repo), always skipping `node_modules target .venv venv __pycache__ .git .pil dist .idea .vs`, `.env`, `.env.*` and the output file itself. `build` writes a deflated zip whose entries live under one top folder and use forward slashes on every OS. Also reused by [[dev todo]] for its skip list (`is_excluded`).
