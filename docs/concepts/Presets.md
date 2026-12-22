# Presets (built-in languages)

`dev new` starts from one of 14 built-in presets. Each creates a README, a `.gitignore` for that language (plus `.env`, `.env.*` and `dist/` everywhere), the language's files and, optionally, `docs/` notes and a `CHANGELOG.md`. Every one is minimal but real: a build or run command works right away.

| Id | You get | Try it |
|---|---|---|
| `rust` | Cargo binary | `cargo run` |
| `rust-lib` | Cargo library with a unit test | `cargo test` |
| `node` | `package.json`, `index.js`, a `node:test` test | `npm test` |
| `typescript` | `tsconfig.json`, `src/index.ts`, `tsc` build | `npm i && npm run build && npm start` |
| `python` | src layout, hatchling build, `__main__`, a pytest test | `python -m pip install -e . && pytest` |
| `go` | `go.mod`, `main.go`, a test | `go test ./...` |
| `c` | `Makefile`, `src/main.c` | `make run` |
| `cpp` | CMake, C++17 | `cmake -B build && cmake --build build` |
| `java` | Maven `pom.xml`, Java 17 | `mvn package` |
| `csharp` | .NET 8 console | `dotnet run` |
| `lua` | `main.lua` | `lua main.lua` |
| `bash` | strict-mode script, made executable | `./main.sh` |
| `html` | `index.html`, `style.css`, `script.js` | open `index.html` |
| `blank` | only the common files | |

Names that start with a digit are refused for `rust`, `rust-lib` and `csharp` (the tools reject them); Python and Java get a safe folder name (`_2048`) from `{{name_ident}}`.

For languages whose manifest has no version `dev ship` can edit (go, c, cpp, java, csharp, lua, bash, html, blank) a `VERSION` file is created so [[dev ship]] works at once.

Make your own: [[Writing a Preset]]. Code: [[templates]] (the table is `BUILTINS`).
