//! Doc: docs/modules/templates.md
//!
//! Project presets for `dev new`. A preset is a set of files with `{{name}}`-style placeholders. Fourteen come
//! built in; your own live in `~/.dev/templates/<id>/` (a folder with a `template.toml` and the files) and can
//! build on a built-in one with `extends`. A custom preset with the same id as a built-in one replaces it.
use anyhow::{anyhow, bail, Context, Result};
use regex::Regex;
use serde::Deserialize;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Component, Path, PathBuf};

pub const MANIFEST: &str = "template.toml";
const MAX_FILE_BYTES: u64 = 5 * 1024 * 1024;
const MAX_EXTENDS_DEPTH: u32 = 5;

// ---------- variables and rendering ----------

pub const KNOWN_VARS: &[&str] = &["name", "name_snake", "name_ident", "name_pascal", "name_upper", "name_title", "author", "email", "year", "date"];

fn words(name: &str) -> Vec<String> {
    name.split(|c: char| c == '-' || c == '_' || c == ' ').filter(|w| !w.is_empty()).map(str::to_string).collect()
}

fn capitalize(w: &str) -> String {
    let mut c = w.chars();
    c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
}

/// The variables every preset can use, derived from the project name.
pub fn name_vars(name: &str) -> BTreeMap<String, String> {
    let snake = name.replace('-', "_");
    let ident = if snake.chars().next().map_or(false, |c| c.is_ascii_digit()) { format!("_{snake}") } else { snake.clone() };
    let mut v = BTreeMap::new();
    v.insert("name".to_string(), name.to_string());
    v.insert("name_snake".to_string(), snake.clone());
    v.insert("name_ident".to_string(), ident);
    v.insert("name_pascal".to_string(), words(name).iter().map(|w| capitalize(w)).collect());
    v.insert("name_upper".to_string(), snake.to_uppercase());
    v.insert("name_title".to_string(), words(name).iter().map(|w| capitalize(w)).collect::<Vec<_>>().join(" "));
    v
}

/// Replace `{{key}}` (spaces allowed inside) for the keys in `vars`. Anything else, such as `${{ matrix.os }}`
/// in a workflow file, is left alone. `\{{` writes a literal `{{`.
pub fn render(text: &str, vars: &BTreeMap<String, String>) -> String {
    let re = Regex::new(r"(\\)?\{\{\s*([A-Za-z_][A-Za-z0-9_]*)\s*\}\}").unwrap();
    re.replace_all(text, |c: &regex::Captures| {
        let whole = c.get(0).unwrap().as_str();
        if c.get(1).is_some() {
            return whole[1..].to_string();
        }
        vars.get(&c[2]).cloned().unwrap_or_else(|| whole.to_string())
    })
    .into_owned()
}

fn render_bytes(bytes: &[u8], vars: &BTreeMap<String, String>) -> Vec<u8> {
    match std::str::from_utf8(bytes) {
        Ok(t) => render(t, vars).into_bytes(),
        Err(_) => bytes.to_vec(),
    }
}

/// A rendered path must stay inside the project: no `..`, no absolute paths, no empty parts.
pub fn safe_rel_path(p: &str) -> Result<String> {
    let path = Path::new(p);
    if p.trim().is_empty() || path.is_absolute() || path.components().any(|c| matches!(c, Component::ParentDir | Component::RootDir | Component::Prefix(_))) {
        bail!("the template file path '{p}' would leave the project folder");
    }
    Ok(path.components().filter_map(|c| match c {
        Component::Normal(s) => Some(s.to_string_lossy().to_string()),
        _ => None,
    }).collect::<Vec<_>>().join("/"))
}

// ---------- the built-in presets ----------

pub struct Builtin {
    pub id: &'static str,
    pub description: &'static str,
    pub files: &'static [(&'static str, &'static str)],
    pub gitignore: &'static [&'static str],
    /// ship reads the version from a VERSION file (the manifest has no version `dev ship` can edit)
    pub version_file: bool,
    pub executable: &'static [&'static str],
    /// the name must start with a letter or underscore (cargo, Java and C# reject names that start with a digit)
    pub letter_first: bool,
}

pub const BUILTINS: &[Builtin] = &[
    Builtin {
        id: "rust",
        description: "Cargo binary with a tests-ready layout",
        files: &[("Cargo.toml", "[package]\nname = \"{{name}}\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[dependencies]\n"), ("src/main.rs", "fn main() {\n    println!(\"hello from {{name}}\");\n}\n")],
        gitignore: &["target/"],
        version_file: false,
        executable: &[],
        letter_first: true,
    },
    Builtin {
        id: "rust-lib",
        description: "Cargo library with a unit test",
        files: &[
            ("Cargo.toml", "[package]\nname = \"{{name}}\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[dependencies]\n"),
            ("src/lib.rs", "pub fn add(a: i32, b: i32) -> i32 {\n    a + b\n}\n\n#[cfg(test)]\nmod tests {\n    use super::*;\n\n    #[test]\n    fn it_adds() {\n        assert_eq!(add(2, 3), 5);\n    }\n}\n"),
        ],
        gitignore: &["target/", "Cargo.lock"],
        version_file: false,
        executable: &[],
        letter_first: true,
    },
    Builtin {
        id: "node",
        description: "Node.js (JavaScript) with the built-in test runner",
        files: &[
            ("package.json", "{\n  \"name\": \"{{name}}\",\n  \"version\": \"0.1.0\",\n  \"main\": \"index.js\",\n  \"scripts\": {\n    \"start\": \"node index.js\",\n    \"test\": \"node --test\"\n  }\n}\n"),
            ("index.js", "console.log('hello from {{name}}');\n"),
            ("test/index.test.js", "const test = require('node:test');\nconst assert = require('node:assert');\n\ntest('arithmetic still works', () => {\n  assert.strictEqual(1 + 1, 2);\n});\n"),
        ],
        gitignore: &["node_modules/"],
        version_file: false,
        executable: &[],
        letter_first: false,
    },
    Builtin {
        id: "typescript",
        description: "Node.js with TypeScript (tsc build)",
        files: &[
            ("package.json", "{\n  \"name\": \"{{name}}\",\n  \"version\": \"0.1.0\",\n  \"main\": \"dist/index.js\",\n  \"scripts\": {\n    \"build\": \"tsc\",\n    \"start\": \"node dist/index.js\"\n  },\n  \"devDependencies\": {\n    \"@types/node\": \"^20.0.0\",\n    \"typescript\": \"^5.4.0\"\n  }\n}\n"),
            ("tsconfig.json", "{\n  \"compilerOptions\": {\n    \"target\": \"ES2022\",\n    \"module\": \"commonjs\",\n    \"outDir\": \"dist\",\n    \"rootDir\": \"src\",\n    \"strict\": true,\n    \"esModuleInterop\": true,\n    \"skipLibCheck\": true\n  },\n  \"include\": [\"src\"]\n}\n"),
            ("src/index.ts", "const greeting: string = 'hello from {{name}}';\nconsole.log(greeting);\n"),
        ],
        gitignore: &["node_modules/"],
        version_file: false,
        executable: &[],
        letter_first: false,
    },
    Builtin {
        id: "python",
        description: "Python package (src layout, hatchling, pytest)",
        files: &[
            ("pyproject.toml", "[build-system]\nrequires = [\"hatchling\"]\nbuild-backend = \"hatchling.build\"\n\n[project]\nname = \"{{name}}\"\nversion = \"0.1.0\"\nrequires-python = \">=3.10\"\n\n[project.scripts]\n{{name}} = \"{{name_ident}}:main\"\n\n[tool.hatch.build.targets.wheel]\npackages = [\"src/{{name_ident}}\"]\n\n[tool.pytest.ini_options]\npythonpath = [\"src\"]\n"),
            ("src/{{name_ident}}/__init__.py", "def main() -> None:\n    print(\"hello from {{name}}\")\n"),
            ("src/{{name_ident}}/__main__.py", "from . import main\n\nmain()\n"),
            ("tests/test_basic.py", "from {{name_ident}} import main\n\n\ndef test_main_prints_a_greeting(capsys):\n    main()\n    assert \"hello\" in capsys.readouterr().out\n"),
        ],
        gitignore: &[".venv/", "__pycache__/", "*.egg-info/", ".pytest_cache/"],
        version_file: false,
        executable: &[],
        letter_first: false,
    },
    Builtin {
        id: "go",
        description: "Go module with a test",
        files: &[
            ("go.mod", "module {{name_snake}}\n\ngo 1.22\n"),
            ("main.go", "package main\n\nimport \"fmt\"\n\nfunc greeting() string {\n\treturn \"hello from {{name}}\"\n}\n\nfunc main() {\n\tfmt.Println(greeting())\n}\n"),
            ("main_test.go", "package main\n\nimport \"testing\"\n\nfunc TestGreeting(t *testing.T) {\n\tif greeting() == \"\" {\n\t\tt.Fatal(\"empty greeting\")\n\t}\n}\n"),
        ],
        gitignore: &["bin/", "*.exe"],
        version_file: true,
        executable: &[],
        letter_first: false,
    },
    Builtin {
        id: "c",
        description: "C with a Makefile",
        files: &[
            ("Makefile", "CC ?= cc\nCFLAGS ?= -Wall -Wextra -O2\nTARGET = build/{{name}}\n\nall: $(TARGET)\n\n$(TARGET): src/main.c\n\t@mkdir -p build\n\t$(CC) $(CFLAGS) -o $@ $<\n\nrun: all\n\t./$(TARGET)\n\nclean:\n\trm -rf build\n\n.PHONY: all run clean\n"),
            ("src/main.c", "#include <stdio.h>\n\nint main(void) {\n    printf(\"hello from {{name}}\\n\");\n    return 0;\n}\n"),
        ],
        gitignore: &["build/", "*.o"],
        version_file: true,
        executable: &[],
        letter_first: false,
    },
    Builtin {
        id: "cpp",
        description: "C++17 with CMake",
        files: &[
            ("CMakeLists.txt", "cmake_minimum_required(VERSION 3.16)\nproject({{name}} VERSION 0.1.0 LANGUAGES CXX)\n\nset(CMAKE_CXX_STANDARD 17)\nset(CMAKE_CXX_STANDARD_REQUIRED ON)\n\nadd_executable({{name}} src/main.cpp)\n"),
            ("src/main.cpp", "#include <iostream>\n\nint main() {\n    std::cout << \"hello from {{name}}\" << std::endl;\n    return 0;\n}\n"),
        ],
        gitignore: &["build/", "cmake-build-*/"],
        version_file: true,
        executable: &[],
        letter_first: false,
    },
    Builtin {
        id: "java",
        description: "Java 17 with Maven",
        files: &[
            ("pom.xml", "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<project xmlns=\"http://maven.apache.org/POM/4.0.0\"\n         xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\"\n         xsi:schemaLocation=\"http://maven.apache.org/POM/4.0.0 http://maven.apache.org/xsd/maven-4.0.0.xsd\">\n  <modelVersion>4.0.0</modelVersion>\n\n  <groupId>com.example</groupId>\n  <artifactId>{{name}}</artifactId>\n  <version>0.1.0</version>\n  <packaging>jar</packaging>\n\n  <properties>\n    <maven.compiler.release>17</maven.compiler.release>\n    <project.build.sourceEncoding>UTF-8</project.build.sourceEncoding>\n  </properties>\n</project>\n"),
            ("src/main/java/{{name_ident}}/Main.java", "package {{name_ident}};\n\npublic class Main {\n    public static void main(String[] args) {\n        System.out.println(\"hello from {{name}}\");\n    }\n}\n"),
        ],
        gitignore: &["target/", "*.class"],
        version_file: true,
        executable: &[],
        letter_first: false,
    },
    Builtin {
        id: "csharp",
        description: ".NET 8 console app",
        files: &[
            ("{{name}}.csproj", "<Project Sdk=\"Microsoft.NET.Sdk\">\n\n  <PropertyGroup>\n    <OutputType>Exe</OutputType>\n    <TargetFramework>net8.0</TargetFramework>\n    <ImplicitUsings>enable</ImplicitUsings>\n    <Nullable>enable</Nullable>\n  </PropertyGroup>\n\n</Project>\n"),
            ("Program.cs", "Console.WriteLine(\"hello from {{name}}\");\n"),
        ],
        gitignore: &["bin/", "obj/"],
        version_file: true,
        executable: &[],
        letter_first: true,
    },
    Builtin {
        id: "lua",
        description: "Lua script project",
        files: &[("main.lua", "print(\"hello from {{name}}\")\n")],
        gitignore: &[],
        version_file: true,
        executable: &[],
        letter_first: false,
    },
    Builtin {
        id: "bash",
        description: "Bash script (strict mode, executable)",
        files: &[("main.sh", "#!/usr/bin/env bash\nset -euo pipefail\n\necho \"hello from {{name}}\"\n")],
        gitignore: &[],
        version_file: true,
        executable: &["main.sh"],
        letter_first: false,
    },
    Builtin {
        id: "html",
        description: "Static web page (HTML, CSS, JS)",
        files: &[
            ("index.html", "<!doctype html>\n<html lang=\"en\">\n<head>\n  <meta charset=\"utf-8\">\n  <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n  <title>{{name_title}}</title>\n  <link rel=\"stylesheet\" href=\"style.css\">\n</head>\n<body>\n  <h1>{{name_title}}</h1>\n  <p id=\"message\"></p>\n  <script src=\"script.js\"></script>\n</body>\n</html>\n"),
            ("style.css", "body {\n  font-family: system-ui, sans-serif;\n  max-width: 40rem;\n  margin: 3rem auto;\n  padding: 0 1rem;\n}\n"),
            ("script.js", "document.getElementById('message').textContent = 'hello from {{name}}';\n"),
        ],
        gitignore: &[],
        version_file: true,
        executable: &[],
        letter_first: false,
    },
    Builtin { id: "blank", description: "just README, docs, VERSION and CHANGELOG", files: &[], gitignore: &[], version_file: true, executable: &[], letter_first: false },
];

// ---------- custom presets ----------

#[derive(Debug, Default, Deserialize, Clone)]
#[serde(default)]
pub struct Manifest {
    pub description: String,
    /// Start from this preset (built in or custom) and add or replace files.
    pub extends: Option<String>,
    /// Files that must be executable after creation (Linux and macOS).
    pub executable: Vec<String>,
    /// Add a VERSION file when the person wants versioning (for projects whose manifest has no version).
    pub version_file: bool,
    /// Extra .gitignore lines.
    pub gitignore: Vec<String>,
    /// Extra variables with default values; `dev new --var key=value` overrides them.
    pub vars: BTreeMap<String, String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Origin {
    Builtin,
    Custom(PathBuf),
}

#[derive(Debug, Clone)]
pub struct Preset {
    pub id: String,
    pub description: String,
    pub origin: Origin,
    pub extends: Option<String>,
    pub overrides_builtin: bool,
    pub vars: BTreeMap<String, String>,
    pub letter_first: bool,
}

pub fn valid_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 40 && id.chars().next().map_or(false, |c| c.is_ascii_alphanumeric()) && id.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_')
}

pub fn read_manifest(dir: &Path) -> Result<Manifest> {
    let path = dir.join(MANIFEST);
    let text = fs::read_to_string(&path).with_context(|| format!("reading {}", path.display()))?;
    let m: Manifest = toml::from_str(&text).map_err(|e| anyhow!("{} is not valid: {e}", path.display()))?;
    for k in m.vars.keys() {
        if !Regex::new(r"^[a-z_][a-z0-9_]*$").unwrap().is_match(k) {
            bail!("{}: the variable name '{k}' must be lower-case letters, digits and _", path.display());
        }
        if KNOWN_VARS.contains(&k.as_str()) {
            bail!("{}: '{k}' is a built-in variable and cannot be redefined in [vars]", path.display());
        }
    }
    Ok(m)
}

fn builtin_preset(b: &Builtin) -> Preset {
    Preset { id: b.id.to_string(), description: b.description.to_string(), origin: Origin::Builtin, extends: None, overrides_builtin: false, vars: BTreeMap::new(), letter_first: b.letter_first }
}

/// All presets: the built-in ones in order, then your own. A custom preset with a built-in id replaces it.
/// Broken custom presets are returned in the second list with the reason, never silently dropped.
pub fn presets(templates_dir: &Path) -> (Vec<Preset>, Vec<(String, String)>) {
    let mut out: Vec<Preset> = BUILTINS.iter().map(builtin_preset).collect();
    let mut broken = Vec::new();
    let mut dirs: Vec<PathBuf> = fs::read_dir(templates_dir).map(|rd| rd.flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect()).unwrap_or_default();
    dirs.sort();
    for d in dirs {
        let id = d.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        if id.starts_with('.') {
            continue;
        }
        if !valid_id(&id) {
            broken.push((id, "the folder name must be lower-case letters, digits, - and _".to_string()));
            continue;
        }
        if !d.join(MANIFEST).exists() {
            broken.push((id, format!("no {MANIFEST} in it")));
            continue;
        }
        match read_manifest(&d) {
            Ok(m) => {
                let base_letter_first = m.extends.as_deref().and_then(|e| BUILTINS.iter().find(|b| b.id == e)).map_or(false, |b| b.letter_first);
                let p = Preset { id: id.clone(), description: m.description.clone(), origin: Origin::Custom(d.clone()), extends: m.extends.clone(), overrides_builtin: out.iter().any(|x| x.id == id), vars: m.vars.clone(), letter_first: base_letter_first };
                if let Some(pos) = out.iter().position(|x| x.id == id) {
                    out[pos] = p;
                } else {
                    out.push(p);
                }
            }
            Err(e) => broken.push((id, format!("{e:#}"))),
        }
    }
    (out, broken)
}

pub fn find(templates_dir: &Path, id: &str) -> Result<Preset> {
    let (all, broken) = presets(templates_dir);
    if let Some(p) = all.into_iter().find(|p| p.id == id) {
        return Ok(p);
    }
    if let Some((_, why)) = broken.iter().find(|(i, _)| i == id) {
        bail!("the preset '{id}' is broken: {why}");
    }
    let (all, _) = presets(templates_dir);
    bail!("unknown template '{id}' (available: {})", all.iter().map(|p| p.id.as_str()).collect::<Vec<_>>().join(", "))
}

// ---------- building the file list ----------

#[derive(Debug, Default)]
pub struct Planned {
    pub files: Vec<(String, Vec<u8>)>,
    pub executable: Vec<String>,
}

#[derive(Debug, Clone, Copy)]
pub struct Opts {
    pub versioning: bool,
    pub docs: bool,
}

#[derive(Default)]
struct Layer {
    files: BTreeMap<String, Vec<u8>>,
    executable: Vec<String>,
    version_file: bool,
    gitignore: Vec<String>,
}

fn common_gitignore() -> Vec<&'static str> {
    vec![".env", ".env.*", "dist/"]
}

fn merge_gitignore(existing: Option<&str>, extra: &[String]) -> String {
    let mut lines: Vec<String> = existing.map(|t| t.lines().map(str::to_string).collect()).unwrap_or_default();
    for e in extra {
        if !lines.iter().any(|l| l == e) {
            lines.push(e.clone());
        }
    }
    let mut s = lines.join("\n");
    s.push('\n');
    s
}

fn builtin_layer(b: &Builtin, vars: &BTreeMap<String, String>) -> Result<Layer> {
    let mut l = Layer { version_file: b.version_file, executable: b.executable.iter().map(|s| s.to_string()).collect(), ..Default::default() };
    l.files.insert("README.md".to_string(), render("# {{name}}\n\nDescribe the project here.\n", vars).into_bytes());
    for (path, content) in b.files {
        l.files.insert(safe_rel_path(&render(path, vars))?, render(content, vars).into_bytes());
    }
    let mut ignore: Vec<String> = common_gitignore().into_iter().map(str::to_string).collect();
    ignore.extend(b.gitignore.iter().map(|s| s.to_string()));
    l.files.insert(".gitignore".to_string(), merge_gitignore(None, &ignore).into_bytes());
    Ok(l)
}

fn read_custom_files(dir: &Path, vars: &BTreeMap<String, String>) -> Result<BTreeMap<String, Vec<u8>>> {
    let mut out = BTreeMap::new();
    let walker = ignore::WalkBuilder::new(dir).hidden(false).git_ignore(false).git_exclude(false).git_global(false).parents(false).ignore(false).require_git(false).filter_entry(|e| {
        let n = e.file_name().to_string_lossy();
        !matches!(n.as_ref(), ".git" | ".DS_Store" | "target" | "node_modules")
    }).build();
    for entry in walker.flatten() {
        if !entry.file_type().map_or(false, |t| t.is_file()) {
            continue;
        }
        let p = entry.path();
        let rel = p.strip_prefix(dir).unwrap_or(p).to_string_lossy().replace('\\', "/");
        if rel == MANIFEST {
            continue;
        }
        if fs::metadata(p).map(|m| m.len() > MAX_FILE_BYTES).unwrap_or(true) {
            bail!("{} is bigger than 5 MB; a preset is for starter files, not data", p.display());
        }
        let rel = rel.strip_suffix(".tmpl").map(str::to_string).unwrap_or(rel);
        let rendered_path = safe_rel_path(&render(&rel, vars))?;
        let bytes = fs::read(p).with_context(|| format!("reading {}", p.display()))?;
        out.insert(rendered_path, render_bytes(&bytes, vars));
    }
    Ok(out)
}

fn layer_for(templates_dir: &Path, id: &str, vars: &BTreeMap<String, String>, depth: u32, seen: &mut Vec<String>) -> Result<Layer> {
    if depth > MAX_EXTENDS_DEPTH {
        bail!("presets extend each other too deeply ({})", seen.join(" -> "));
    }
    if seen.iter().any(|s| s == id) {
        seen.push(id.to_string());
        bail!("presets extend each other in a circle ({})", seen.join(" -> "));
    }
    seen.push(id.to_string());
    let custom_dir = templates_dir.join(id);
    if custom_dir.join(MANIFEST).exists() && valid_id(id) {
        let m = read_manifest(&custom_dir)?;
        let mut layer = match m.extends.as_deref() {
            Some(base) => layer_for_base(templates_dir, base, vars, depth + 1, seen, id)?,
            None => Layer::default(),
        };
        for (k, v) in read_custom_files(&custom_dir, vars)? {
            layer.files.insert(k, v);
        }
        layer.executable.extend(m.executable.iter().cloned());
        layer.version_file |= m.version_file;
        layer.gitignore.extend(m.gitignore.iter().cloned());
        return Ok(layer);
    }
    let b = BUILTINS.iter().find(|b| b.id == id).ok_or_else(|| anyhow!("unknown template '{id}'"))?;
    builtin_layer(b, vars)
}

/// A custom preset named like a built-in one and extending it must start from the built-in, not from itself.
fn layer_for_base(templates_dir: &Path, base: &str, vars: &BTreeMap<String, String>, depth: u32, seen: &mut Vec<String>, current: &str) -> Result<Layer> {
    if base == current {
        let b = BUILTINS.iter().find(|b| b.id == base).ok_or_else(|| anyhow!("the preset '{current}' extends itself and there is no built-in '{base}'"))?;
        return builtin_layer(b, vars);
    }
    layer_for(templates_dir, base, vars, depth, seen).map_err(|e| anyhow!("{e:#} (while building '{current}')"))
}

/// Everything `dev new` will write for this preset, with all placeholders filled in.
pub fn plan(templates_dir: &Path, preset: &Preset, vars: &BTreeMap<String, String>, opts: Opts) -> Result<Planned> {
    let mut layer = layer_for(templates_dir, &preset.id, vars, 0, &mut Vec::new())?;
    if !layer.gitignore.is_empty() {
        let existing = layer.files.get(".gitignore").map(|b| String::from_utf8_lossy(b).to_string());
        layer.files.insert(".gitignore".to_string(), merge_gitignore(existing.as_deref(), &layer.gitignore).into_bytes());
    }
    let add = |path: &str, content: String, files: &mut BTreeMap<String, Vec<u8>>| {
        files.entry(path.to_string()).or_insert_with(|| content.into_bytes());
    };
    if opts.versioning {
        if layer.version_file {
            add("VERSION", "0.1.0\n".to_string(), &mut layer.files);
        }
        add("CHANGELOG.md", "# Changelog\n\n".to_string(), &mut layer.files);
    }
    if opts.docs {
        let name = vars.get("name").cloned().unwrap_or_default();
        add("docs/_Index.md", format!("# {name}: docs index\n\n- [[START-HERE]]\n"), &mut layer.files);
        add("docs/START-HERE.md", format!("# Start here\n\nWhat {name} is, how it is laid out, how to run it, and what to do next. Keep this one note enough to start working.\n"), &mut layer.files);
    }
    let mut executable = layer.executable;
    executable.sort();
    executable.dedup();
    Ok(Planned { files: layer.files.into_iter().collect(), executable })
}

/// The defaults for `{{author}}`, `{{email}}`, `{{year}}` and `{{date}}`, plus the name variables.
pub fn all_vars(name: &str, author: Option<String>, email: Option<String>, custom: &BTreeMap<String, String>) -> BTreeMap<String, String> {
    let mut v = name_vars(name);
    v.insert("author".to_string(), author.filter(|a| !a.is_empty()).unwrap_or_else(|| "Your Name".to_string()));
    v.insert("email".to_string(), email.filter(|a| !a.is_empty()).unwrap_or_else(|| "you@example.com".to_string()));
    v.insert("year".to_string(), chrono::Local::now().format("%Y").to_string());
    v.insert("date".to_string(), chrono::Local::now().format("%Y-%m-%d").to_string());
    for (k, val) in custom {
        v.insert(k.clone(), val.clone());
    }
    v
}

// ---------- making presets ----------

pub fn manifest_text(description: &str, extends: Option<&str>) -> String {
    let mut s = String::new();
    s.push_str("# A dev preset. Create a project from it with: dev new my-project --tpl <this folder's name>\n");
    s.push_str("# Every other file in this folder is copied into the new project. {{name}} is replaced by the project name.\n");
    s.push_str("# Also available: {{name_snake}} {{name_ident}} {{name_pascal}} {{name_upper}} {{name_title}} {{author}} {{email}} {{year}} {{date}}\n");
    s.push_str("# File and folder names may contain them too (src/{{name_ident}}/main.py). Name a file x.tmpl to store it as x.\n");
    s.push_str("# Write \\{{name}} to get a literal {{name}}. Unknown {{words}} are left untouched.\n\n");
    s.push_str(&format!("description = {}\n", toml_string(description)));
    match extends {
        Some(e) => s.push_str(&format!("\n# start from the built-in (or custom) preset '{e}' and add or replace files\nextends = {}\n", toml_string(e))),
        None => s.push_str("\n# start from a built-in preset (rust, python, go, ...) and add or replace files:\n# extends = \"python\"\n"),
    }
    s.push_str("\n# files that must be executable on Linux and macOS:\n# executable = [\"scripts/run.sh\"]\n");
    s.push_str("\n# add a VERSION file when versioning is on (for projects whose manifest has no version):\n# version_file = true\n");
    s.push_str("\n# extra lines for .gitignore:\n# gitignore = [\"*.sqlite\"]\n");
    s.push_str("\n# your own variables, with defaults (dev new --var port=9000 overrides them):\n# [vars]\n# port = \"8080\"\n");
    s
}

fn toml_string(s: &str) -> String {
    toml::Value::String(s.to_string()).to_string()
}

/// Create an empty-but-working preset folder to edit.
pub fn init(templates_dir: &Path, id: &str, description: &str, extends: Option<&str>) -> Result<PathBuf> {
    if !valid_id(id) {
        bail!("'{id}' is not a valid preset name: use lower-case letters, digits, - and _ (at most 40)");
    }
    if let Some(e) = extends {
        if !BUILTINS.iter().any(|b| b.id == e) && !templates_dir.join(e).join(MANIFEST).exists() {
            bail!("cannot extend '{e}': there is no built-in or custom preset with that name");
        }
    }
    let dir = templates_dir.join(id);
    if dir.exists() {
        bail!("{} already exists", dir.display());
    }
    fs::create_dir_all(&dir)?;
    fs::write(dir.join(MANIFEST), manifest_text(description, extends))?;
    if extends.is_none() {
        fs::write(dir.join("README.md"), "# {{name}}\n\nCreated from my preset.\n")?;
    } else {
        fs::write(dir.join("NOTES.md.tmpl"), "# {{name}} notes\n\nThis file comes from the preset's own folder. Delete it or put your own files next to it.\n")?;
    }
    Ok(dir)
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct SaveReport {
    pub files: usize,
    pub replacements: usize,
    pub skipped: Vec<String>,
}

fn token_regex(word: &str) -> Regex {
    Regex::new(&format!(r"(?i-u:\b){}(?i-u:\b)", regex::escape(word))).unwrap()
}

/// Turn an existing project into a preset: copy its files (respecting .gitignore) and replace the project's
/// name, as whole words, with `{{name}}`, `{{name_snake}}` and `{{name_pascal}}`.
pub fn save_from_project(root: &Path, templates_dir: &Path, id: &str, project_name: &str, description: &str, replace_names: bool, force: bool) -> Result<SaveReport> {
    if !valid_id(id) {
        bail!("'{id}' is not a valid preset name: use lower-case letters, digits, - and _ (at most 40)");
    }
    let dir = templates_dir.join(id);
    if dir.exists() {
        if !force {
            bail!("{} already exists (use --force to replace it)", dir.display());
        }
        fs::remove_dir_all(&dir)?;
    }
    let vars = name_vars(project_name);
    // longest first, so `MyApp` is not half-replaced by `my`
    let mut pairs: Vec<(String, &str)> = vec![(vars["name"].clone(), "name"), (vars["name_snake"].clone(), "name_snake"), (vars["name_pascal"].clone(), "name_pascal")];
    pairs.dedup_by(|a, b| a.0 == b.0);
    pairs.sort_by_key(|(w, _)| std::cmp::Reverse(w.len()));
    let escape = Regex::new(&format!(r"\{{\{{\s*({})\s*\}}\}}", KNOWN_VARS.join("|"))).unwrap();
    let mut report = SaveReport::default();
    let none = root.join("\0none");
    fs::create_dir_all(&dir)?;
    for path in crate::zipper::collect(root, &none) {
        let rel = path.strip_prefix(root).unwrap_or(&path).to_string_lossy().replace('\\', "/");
        if rel == MANIFEST || fs::metadata(&path).map(|m| m.len() > MAX_FILE_BYTES).unwrap_or(true) {
            report.skipped.push(rel);
            continue;
        }
        let bytes = fs::read(&path)?;
        let (mut out_rel, out_bytes) = match std::str::from_utf8(&bytes) {
            Ok(text) if replace_names => {
                let mut t = escape.replace_all(text, "\\{{$1}}").into_owned();
                for (word, key) in &pairs {
                    let re = token_regex(word);
                    report.replacements += re.find_iter(&t).count();
                    t = re.replace_all(&t, format!("{{{{{key}}}}}")).into_owned();
                }
                (rel.clone(), t.into_bytes())
            }
            _ => (rel.clone(), bytes),
        };
        if replace_names {
            for (word, key) in &pairs {
                out_rel = token_regex(word).replace_all(&out_rel, format!("{{{{{key}}}}}")).into_owned();
            }
        }
        // a file that is literally called template.toml would collide with the manifest
        let target = dir.join(&out_rel);
        if let Some(d) = target.parent() {
            fs::create_dir_all(d)?;
        }
        fs::write(&target, out_bytes)?;
        report.files += 1;
    }
    fs::write(dir.join(MANIFEST), manifest_text(description, None))?;
    Ok(report)
}

pub fn remove(templates_dir: &Path, id: &str) -> Result<()> {
    if !valid_id(id) {
        bail!("'{id}' is not a valid preset name");
    }
    let dir = templates_dir.join(id);
    if !dir.join(MANIFEST).exists() {
        if BUILTINS.iter().any(|b| b.id == id) {
            bail!("'{id}' is built in and cannot be removed (you can replace it by making your own preset with the same name)");
        }
        bail!("there is no custom preset '{id}' in {}", templates_dir.display());
    }
    fs::remove_dir_all(&dir).with_context(|| format!("removing {}", dir.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vars(name: &str) -> BTreeMap<String, String> {
        all_vars(name, Some("Ada".into()), Some("ada@example.com".into()), &BTreeMap::new())
    }

    fn opts() -> Opts {
        Opts { versioning: true, docs: true }
    }

    fn names(p: &Planned) -> Vec<&str> {
        p.files.iter().map(|(n, _)| n.as_str()).collect()
    }

    fn text(p: &Planned, file: &str) -> String {
        String::from_utf8(p.files.iter().find(|(n, _)| n == file).unwrap_or_else(|| panic!("{file} missing in {:?}", names(p))).1.clone()).unwrap()
    }

    #[test]
    fn name_variables_cover_the_usual_spellings() {
        let v = name_vars("my-cool_app");
        assert_eq!(v["name"], "my-cool_app");
        assert_eq!(v["name_snake"], "my_cool_app");
        assert_eq!(v["name_pascal"], "MyCoolApp");
        assert_eq!(v["name_upper"], "MY_COOL_APP");
        assert_eq!(v["name_title"], "My Cool App");
        assert_eq!(name_vars("2048")["name_ident"], "_2048", "an identifier cannot start with a digit");
        assert_eq!(name_vars("game")["name_ident"], "game");
    }

    #[test]
    fn rendering_replaces_known_names_only() {
        let v = vars("demo");
        assert_eq!(render("a {{name}} b {{ name_upper }} c {{unknown}}", &v), "a demo b DEMO c {{unknown}}");
        assert_eq!(render("run: echo ${{ matrix.os }}", &v), "run: echo ${{ matrix.os }}", "GitHub Actions expressions survive");
        assert_eq!(render("literal \\{{name}} here", &v), "literal {{name}} here");
        assert_eq!(render("by {{author}} <{{email}}>", &v), "by Ada <ada@example.com>");
        assert_eq!(render("{{ year }}", &v), chrono::Local::now().format("%Y").to_string());
    }

    #[test]
    fn paths_cannot_escape_the_project() {
        assert_eq!(safe_rel_path("src/main.rs").unwrap(), "src/main.rs");
        assert_eq!(safe_rel_path("./a//b").unwrap(), "a/b");
        for bad in ["../x", "a/../../x", "/etc/passwd", "", "  "] {
            assert!(safe_rel_path(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn there_are_fourteen_built_in_languages_with_unique_ids() {
        let ids: Vec<&str> = BUILTINS.iter().map(|b| b.id).collect();
        assert_eq!(ids.len(), 14);
        let mut sorted = ids.clone();
        sorted.sort();
        sorted.dedup();
        assert_eq!(sorted.len(), ids.len());
        for want in ["rust", "rust-lib", "node", "typescript", "python", "go", "c", "cpp", "java", "csharp", "lua", "bash", "html", "blank"] {
            assert!(ids.contains(&want), "{want}");
        }
        assert!(ids.iter().all(|i| valid_id(i)));
    }

    #[test]
    fn every_built_in_renders_without_leftover_placeholders() {
        let d = tempfile::tempdir().unwrap();
        for b in BUILTINS {
            let p = find(d.path(), b.id).unwrap();
            let planned = plan(d.path(), &p, &vars("demo-app"), opts()).unwrap();
            assert!(names(&planned).contains(&"README.md") && names(&planned).contains(&".gitignore") && names(&planned).contains(&"CHANGELOG.md"), "{}", b.id);
            for (path, bytes) in &planned.files {
                let t = String::from_utf8(bytes.clone()).unwrap();
                assert!(!path.contains("{{") && !t.contains("{{name") && !t.contains("{{ name"), "{}: {path} still has a placeholder", b.id);
            }
            assert_eq!(names(&planned).contains(&"VERSION"), b.version_file, "{}", b.id);
            assert!(text(&planned, ".gitignore").contains(".env"), "{}", b.id);
        }
    }

    #[test]
    fn manifests_of_the_built_ins_are_valid_files_of_their_kind() {
        let d = tempfile::tempdir().unwrap();
        let get = |id: &str| plan(d.path(), &find(d.path(), id).unwrap(), &vars("demo-app"), opts()).unwrap();
        let rust = get("rust");
        let cargo: toml::Value = text(&rust, "Cargo.toml").parse().unwrap();
        assert_eq!(cargo["package"]["name"].as_str(), Some("demo-app"));
        let node = get("node");
        let pkg: serde_json::Value = serde_json::from_str(&text(&node, "package.json")).unwrap();
        assert_eq!(pkg["name"], "demo-app");
        assert_eq!(pkg["scripts"]["test"], "node --test");
        let ts = get("typescript");
        serde_json::from_str::<serde_json::Value>(&text(&ts, "package.json")).unwrap();
        serde_json::from_str::<serde_json::Value>(&text(&ts, "tsconfig.json")).unwrap();
        let py = get("python");
        let pyproject: toml::Value = text(&py, "pyproject.toml").parse().unwrap();
        assert_eq!(pyproject["project"]["name"].as_str(), Some("demo-app"));
        assert!(names(&py).contains(&"src/demo_app/__init__.py") && names(&py).contains(&"tests/test_basic.py"));
        assert_eq!(pyproject["project"]["scripts"]["demo-app"].as_str(), Some("demo_app:main"));
        assert!(text(&get("go"), "go.mod").starts_with("module demo_app\n"));
        assert!(names(&get("java")).contains(&"src/main/java/demo_app/Main.java"));
        assert!(names(&get("csharp")).contains(&"demo-app.csproj"));
        assert!(text(&get("cpp"), "CMakeLists.txt").contains("project(demo-app VERSION 0.1.0"));
        assert!(text(&get("html"), "index.html").contains("<title>Demo App</title>"));
        assert!(text(&get("c"), "Makefile").contains("\n\t$(CC)"), "make needs real tabs");
    }

    #[test]
    fn digit_names_get_a_safe_package_directory() {
        let d = tempfile::tempdir().unwrap();
        let p = plan(d.path(), &find(d.path(), "python").unwrap(), &vars("2048"), opts()).unwrap();
        assert!(names(&p).contains(&"src/_2048/__init__.py"), "{:?}", names(&p));
        assert!(find(d.path(), "rust").unwrap().letter_first && find(d.path(), "csharp").unwrap().letter_first && !find(d.path(), "go").unwrap().letter_first);
    }

    #[test]
    fn extras_follow_the_options() {
        let d = tempfile::tempdir().unwrap();
        let p = find(d.path(), "go").unwrap();
        let none = plan(d.path(), &p, &vars("x"), Opts { versioning: false, docs: false }).unwrap();
        assert!(!names(&none).contains(&"CHANGELOG.md") && !names(&none).contains(&"VERSION") && !names(&none).iter().any(|n| n.starts_with("docs/")));
        let all = plan(d.path(), &p, &vars("x"), opts()).unwrap();
        assert!(names(&all).contains(&"VERSION") && names(&all).contains(&"docs/START-HERE.md") && text(&all, "VERSION") == "0.1.0\n");
        let rust = plan(d.path(), &find(d.path(), "rust").unwrap(), &vars("x"), opts()).unwrap();
        assert!(!names(&rust).contains(&"VERSION"), "Cargo.toml already has the version");
    }

    #[test]
    fn bash_projects_have_an_executable_script() {
        let d = tempfile::tempdir().unwrap();
        let p = plan(d.path(), &find(d.path(), "bash").unwrap(), &vars("x"), opts()).unwrap();
        assert_eq!(p.executable, ["main.sh"]);
        assert!(text(&p, "main.sh").starts_with("#!/usr/bin/env bash"));
    }

    fn make_custom(dir: &Path, id: &str, manifest: &str, files: &[(&str, &str)]) {
        let d = dir.join(id);
        fs::create_dir_all(&d).unwrap();
        fs::write(d.join(MANIFEST), manifest).unwrap();
        for (p, c) in files {
            let t = d.join(p);
            fs::create_dir_all(t.parent().unwrap()).unwrap();
            fs::write(t, c).unwrap();
        }
    }

    #[test]
    fn a_custom_preset_is_listed_rendered_and_templated_in_its_paths() {
        let d = tempfile::tempdir().unwrap();
        make_custom(d.path(), "api", "description = \"My API\"\n[vars]\nport = \"8080\"\n", &[("src/{{name_snake}}.py", "PORT = {{port}}\nNAME = '{{name}}'\n"), ("Dockerfile.tmpl", "FROM python:3.12\nEXPOSE {{port}}\n"), ("notes/${{ x }}.txt", "keep")]);
        let (all, broken) = presets(d.path());
        assert!(broken.is_empty(), "{broken:?}");
        let p = all.iter().find(|p| p.id == "api").unwrap();
        assert_eq!(p.description, "My API");
        assert!(matches!(p.origin, Origin::Custom(_)) && !p.overrides_builtin);
        let mut v = vars("my-api");
        v.extend(p.vars.clone());
        let planned = plan(d.path(), p, &v, Opts { versioning: false, docs: false }).unwrap();
        assert_eq!(names(&planned), ["Dockerfile", "notes/${{ x }}.txt", "src/my_api.py"]);
        assert_eq!(text(&planned, "src/my_api.py"), "PORT = 8080\nNAME = 'my-api'\n");
        assert_eq!(text(&planned, "Dockerfile"), "FROM python:3.12\nEXPOSE 8080\n");
        assert!(!names(&planned).contains(&MANIFEST), "the manifest is not copied into projects");
    }

    #[test]
    fn extends_starts_from_a_built_in_and_overlays_files() {
        let d = tempfile::tempdir().unwrap();
        make_custom(d.path(), "py-docker", "description = \"python + docker\"\nextends = \"python\"\nexecutable = [\"run.sh\"]\ngitignore = [\"*.sqlite\"]\n", &[("Dockerfile", "FROM python\n# {{name}}\n"), ("README.md", "# custom {{name}}\n"), ("run.sh", "#!/bin/sh\n")]);
        let p = find(d.path(), "py-docker").unwrap();
        assert_eq!(p.extends.as_deref(), Some("python"));
        let planned = plan(d.path(), &p, &vars("svc"), opts()).unwrap();
        assert!(names(&planned).contains(&"pyproject.toml") && names(&planned).contains(&"src/svc/__init__.py"), "base files are kept");
        assert_eq!(text(&planned, "README.md"), "# custom svc\n", "custom files replace base files");
        assert!(text(&planned, ".gitignore").contains(".venv/") && text(&planned, ".gitignore").contains("*.sqlite"));
        assert_eq!(planned.executable, ["run.sh"]);
        assert!(!names(&planned).contains(&"VERSION"));
    }

    #[test]
    fn a_custom_preset_can_replace_a_built_in_one_and_extend_the_original() {
        let d = tempfile::tempdir().unwrap();
        make_custom(d.path(), "rust", "description = \"my rust\"\nextends = \"rust\"\n", &[("rustfmt.toml", "max_width = 100\n")]);
        let (all, _) = presets(d.path());
        let rust = all.iter().find(|p| p.id == "rust").unwrap();
        assert!(rust.overrides_builtin && rust.description == "my rust");
        assert_eq!(all.iter().filter(|p| p.id == "rust").count(), 1);
        let planned = plan(d.path(), rust, &vars("x"), opts()).unwrap();
        assert!(names(&planned).contains(&"Cargo.toml") && names(&planned).contains(&"rustfmt.toml"));
    }

    #[test]
    fn broken_presets_are_reported_not_hidden() {
        let d = tempfile::tempdir().unwrap();
        make_custom(d.path(), "bad-toml", "description = \n", &[]);
        fs::create_dir_all(d.path().join("no-manifest")).unwrap();
        make_custom(d.path(), "Bad Name", "description = \"x\"\n", &[]);
        make_custom(d.path(), "redefines", "[vars]\nname = \"x\"\n", &[]);
        make_custom(d.path(), "ok", "description = \"fine\"\n", &[]);
        let (all, broken) = presets(d.path());
        assert!(all.iter().any(|p| p.id == "ok"));
        let reasons: BTreeMap<_, _> = broken.into_iter().collect();
        assert!(reasons["bad-toml"].contains("not valid"), "{reasons:?}");
        assert!(reasons["no-manifest"].contains("template.toml"));
        assert!(reasons["Bad Name"].contains("lower-case"));
        assert!(reasons["redefines"].contains("built-in variable"));
        assert!(find(d.path(), "bad-toml").unwrap_err().to_string().contains("is broken"));
        assert!(find(d.path(), "nope").unwrap_err().to_string().contains("available:"));
    }

    #[test]
    fn circles_and_missing_bases_are_errors() {
        let d = tempfile::tempdir().unwrap();
        make_custom(d.path(), "a", "extends = \"b\"\n", &[]);
        make_custom(d.path(), "b", "extends = \"a\"\n", &[]);
        make_custom(d.path(), "orphan", "extends = \"nothing\"\n", &[]);
        let a = find(d.path(), "a").unwrap();
        assert!(plan(d.path(), &a, &vars("x"), opts()).unwrap_err().to_string().contains("circle"));
        let o = find(d.path(), "orphan").unwrap();
        assert!(plan(d.path(), &o, &vars("x"), opts()).unwrap_err().to_string().contains("unknown template 'nothing'"));
    }

    #[test]
    fn a_path_that_renders_outside_the_project_is_refused() {
        let d = tempfile::tempdir().unwrap();
        make_custom(d.path(), "evil", "description = \"x\"\n[vars]\nwhere = \"../../escape\"\n", &[("{{where}}/x.txt", "x")]);
        let p = find(d.path(), "evil").unwrap();
        let mut v = vars("x");
        v.extend(p.vars.clone());
        assert!(plan(d.path(), &p, &v, opts()).unwrap_err().to_string().contains("leave the project"));
    }

    #[test]
    fn init_makes_a_working_preset_and_refuses_bad_input() {
        let d = tempfile::tempdir().unwrap();
        let dir = init(d.path(), "mine", "my preset", None).unwrap();
        assert!(dir.join(MANIFEST).exists());
        let p = find(d.path(), "mine").unwrap();
        let planned = plan(d.path(), &p, &vars("proj"), Opts { versioning: false, docs: false }).unwrap();
        assert_eq!(text(&planned, "README.md"), "# proj\n\nCreated from my preset.\n");
        assert!(init(d.path(), "mine", "x", None).unwrap_err().to_string().contains("already exists"));
        assert!(init(d.path(), "Bad Name", "x", None).is_err());
        assert!(init(d.path(), "x2", "x", Some("nosuch")).unwrap_err().to_string().contains("cannot extend"));
        init(d.path(), "from-go", "go plus", Some("go")).unwrap();
        let g = plan(d.path(), &find(d.path(), "from-go").unwrap(), &vars("proj"), opts()).unwrap();
        assert!(names(&g).contains(&"go.mod") && names(&g).contains(&"NOTES.md"));
    }

    #[test]
    fn the_manifest_text_the_tool_writes_parses_back() {
        let m: Manifest = toml::from_str(&manifest_text("a \"quoted\" description", Some("rust"))).unwrap();
        assert_eq!(m.description, "a \"quoted\" description");
        assert_eq!(m.extends.as_deref(), Some("rust"));
        let m: Manifest = toml::from_str(&manifest_text("plain", None)).unwrap();
        assert!(m.extends.is_none());
    }

    #[test]
    fn saving_a_project_replaces_its_name_as_whole_words_and_round_trips() {
        let proj = tempfile::tempdir().unwrap();
        let r = proj.path();
        fs::create_dir_all(r.join("src/my_tool")).unwrap();
        fs::write(r.join("Cargo.toml"), "[package]\nname = \"my-tool\"\nversion = \"0.1.0\"\n").unwrap();
        fs::write(r.join("src/my_tool/lib.rs"), "pub struct MyTool;\n// my-tool helper; mytools stays, my-tool-extra too\nconst NAME: &str = \"my-tool\";\n").unwrap();
        fs::write(r.join("keep.txt"), "uses {{name}} literally\n").unwrap();
        fs::write(r.join(".gitignore"), "ignored.txt\n").unwrap();
        fs::write(r.join("ignored.txt"), "nope").unwrap();
        let store = tempfile::tempdir().unwrap();
        let rep = save_from_project(r, store.path(), "tool", "my-tool", "my tool preset", true, false).unwrap();
        assert!(rep.files >= 4 && rep.replacements >= 4, "{rep:?}");
        let saved = fs::read_to_string(store.path().join("tool/src/{{name_snake}}/lib.rs")).unwrap();
        assert!(saved.contains("pub struct {{name_pascal}};") && saved.contains("const NAME: &str = \"{{name}}\";"), "{saved}");
        assert!(saved.contains("mytools stays"), "only whole words are replaced: {saved}");
        assert!(!store.path().join("tool/ignored.txt").exists(), ".gitignore is respected");
        // creating a project from the saved preset reproduces the original with the new name
        let p = find(store.path(), "tool").unwrap();
        assert_eq!(p.description, "my tool preset");
        let planned = plan(store.path(), &p, &vars("other-thing"), Opts { versioning: false, docs: false }).unwrap();
        assert!(names(&planned).contains(&"src/other_thing/lib.rs"), "{:?}", names(&planned));
        assert!(text(&planned, "src/other_thing/lib.rs").contains("pub struct OtherThing;"));
        assert!(text(&planned, "Cargo.toml").contains("name = \"other-thing\""));
        assert_eq!(text(&planned, "keep.txt"), "uses {{name}} literally\n", "a literal {{name}} in the original survives the round trip");
        assert!(save_from_project(r, store.path(), "tool", "my-tool", "x", true, false).unwrap_err().to_string().contains("already exists"));
        save_from_project(r, store.path(), "tool", "my-tool", "again", false, true).unwrap();
        assert!(store.path().join("tool/src/my_tool/lib.rs").exists(), "--no-replace keeps the names");
    }

    #[test]
    fn removing_only_touches_custom_presets() {
        let d = tempfile::tempdir().unwrap();
        init(d.path(), "mine", "x", None).unwrap();
        remove(d.path(), "mine").unwrap();
        assert!(!d.path().join("mine").exists());
        assert!(remove(d.path(), "rust").unwrap_err().to_string().contains("built in"));
        assert!(remove(d.path(), "ghost").unwrap_err().to_string().contains("no custom preset"));
        assert!(remove(d.path(), "../x").is_err());
    }
}
