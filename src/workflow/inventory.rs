use super::*;
fn languages(key: &str) -> &'static str {
    match key {
        "ts" | "tsx" => "TypeScript",
        "js" | "jsx" | "mjs" | "cjs" => "JavaScript",
        "py" => "Python",
        "rs" => "Rust",
        "go" => "Go",
        "java" => "Java",
        "kt" => "Kotlin",
        "scala" => "Scala",
        "cs" => "C#",
        "swift" => "Swift",
        "rb" => "Ruby",
        "php" => "PHP",
        "c" | "h" => "C",
        "cpp" | "cc" | "hpp" => "C++",
        "zig" => "Zig",
        "ex" | "exs" => "Elixir",
        "sh" | "bash" => "Shell",
        "sql" => "SQL",
        "hs" => "Haskell",
        "ml" => "OCaml",
        "lua" => "Lua",
        "dart" => "Dart",
        "r" => "R",
        "jl" => "Julia",
        "lean" => "Lean",
        "v" => "Coq/Verilog",
        "qnt" => "Quint",
        "tla" => "TLA+",
        "dfy" => "Dafny",
        "als" => "Alloy",
        "smt2" => "SMT-LIB",
        _ => "",
    }
}
pub(super) fn language(key: &str) -> &'static str {
    match key {
        "ada" | "adb" | "ads" => "Ada",
        "asm" => "Assembly",
        "bash" | "fish" | "sh" | "zsh" => "Shell",
        "c" | "h" => "C",
        "cc" | "cpp" | "cxx" | "hpp" => "C++",
        "cjs" | "js" | "jsx" | "mjs" => "JavaScript",
        "clj" | "cljs" => "Clojure",
        "cmake" => "CMake",
        "cob" => "COBOL",
        "cr" => "Crystal",
        "cs" => "C#",
        "d" => "D",
        "dart" => "Dart",
        "el" => "Emacs Lisp",
        "elm" => "Elm",
        "erl" => "Erlang",
        "ex" | "exs" => "Elixir",
        "f" | "f90" => "Fortran",
        "fs" | "fsx" => "F#",
        "go" => "Go",
        "groovy" => "Groovy",
        "hs" => "Haskell",
        "java" => "Java",
        "jl" => "Julia",
        "kt" | "kts" => "Kotlin",
        "lua" => "Lua",
        "m" => "Objective-C",
        "ml" | "mli" => "OCaml",
        "mm" => "Objective-C++",
        "nim" => "Nim",
        "nix" => "Nix",
        "pas" => "Pascal",
        "php" => "PHP",
        "pl" | "pm" => "Perl",
        "proto" => "Protocol Buffers",
        "ps1" => "PowerShell",
        "py" | "pyi" => "Python",
        "r" => "R",
        "rb" => "Ruby",
        "rs" => "Rust",
        "scala" => "Scala",
        "sol" => "Solidity",
        "sql" => "SQL",
        "sv" => "SystemVerilog",
        "svelte" => "Svelte",
        "swift" => "Swift",
        "ts" | "tsx" => "TypeScript",
        "v" => "Verilog",
        "vb" => "Visual Basic",
        "vhd" | "vhdl" => "VHDL",
        "vue" => "Vue",
        "wgsl" => "WGSL",
        "zig" => "Zig",
        _ => "",
    }
}
fn proof_language(key: &str) -> &'static str {
    match key {
        "agda" => "Agda",
        "ael" => "AEL",
        "als" => "Alloy",
        "bpl" => "Boogie",
        "dfy" => "Dafny",
        "fst" => "F*",
        "lean" => "Lean",
        "pml" => "Promela",
        "ql" | "qll" => "CodeQL",
        "qnt" => "Quint",
        "smt2" => "SMT-LIB",
        "thy" => "Isabelle",
        "tla" => "TLA+",
        "why" => "Why3",
        _ => "",
    }
}
const MANIFESTS: &[&str] = &[
    "build.gradle",
    "build.gradle.kts",
    "build.sbt",
    "cargo.lock",
    "cargo.toml",
    "cmakelists.txt",
    "composer.json",
    "deno.json",
    "deno.jsonc",
    "docker-compose.yml",
    "dockerfile",
    "flake.nix",
    "gemfile",
    "go.mod",
    "go.sum",
    "go.work",
    "justfile",
    "lakefile.toml",
    "lean-toolchain",
    "makefile",
    "mix.exs",
    "package-lock.json",
    "package.json",
    "pipfile",
    "pnpm-lock.yaml",
    "pom.xml",
    "pyproject.toml",
    "requirements.txt",
    "setup.cfg",
    "setup.py",
    "tsconfig.json",
    "uv.lock",
    "yarn.lock",
];
const SKIP_DIRECTORIES: &[&str] = &[
    ".aider",
    ".aws",
    ".cache",
    ".git",
    ".hg",
    ".lake",
    ".next",
    ".nomad",
    ".pytest_cache",
    ".specify",
    ".ssh",
    ".svn",
    ".terraform",
    ".venv",
    ".worktrees",
    "__pycache__",
    "bower_components",
    "build",
    "coverage",
    "dist",
    "node_modules",
    "out",
    "target",
    "third-party",
    "third_party",
    "vendor",
    "venv",
];
const IGNORED: &[&str] = &[
    "node_modules",
    "vendor",
    "third_party",
    "third-party",
    "build",
    "dist",
    "target",
    "coverage",
    "out",
    "generated",
    "__pycache__",
    "venv",
    "_build",
    "deps",
    "_apalache-out",
    "captures",
    "agent-runs",
    "cli-report",
    "bower_components",
    "pods",
];
const HIDDEN: &[&str] = &[
    ".github",
    ".circleci",
    ".gitlab-ci.yml",
    ".travis.yml",
    ".ael",
];
fn reviews(key: &str) -> &'static str {
    match key {
        "fix" => {
            "Check the historical diff and reproduce the regression before proposing a prevention rule."
        }
        "contract" => {
            "Check the precondition, postcondition or invariant against the production caller and its result."
        }
        "assertion" => {
            "Identify the state this assertion excludes and try a counterexample through a public entry point."
        }
        "guard" => {
            "Compare both sides of the branch with the intended boundary and test the rejection path."
        }
        "test" => {
            "Check which behavior this test observes and whether a mutation of the production path breaks it."
        }
        _ => "",
    }
}
fn probes(key: &str) -> &'static str {
    match key {
        "assertion" => {
            "Drive the public operation with boundary inputs and check whether this asserted condition can become false."
        }
        "test" => {
            "Replay the named scenario through the public operation with one changed boundary input or event order."
        }
        "requirement" => {
            "State the expected result as an observable condition and try an edge case or operation order that would contradict it."
        }
        "formal" => {
            "Trace the property to an executable operation and look for a production state or event order the model or proof assumptions exclude."
        }
        _ => "",
    }
}
#[derive(Copy, Clone, PartialEq)]
pub(super) enum Mode {
    Coverage,
    Inventory,
    Discover,
}
fn skip(name: &str, top: bool, mode: Mode) -> bool {
    let lower = name.to_lowercase();
    if mode == Mode::Discover {
        return SKIP_DIRECTORIES.contains(&lower.as_str())||re!(r"(?i)^(?:\.env(?:\..*)?|\.netrc|\.npmrc|\.pypirc|\.git-credentials|id_(?:rsa|dsa|ed25519|ecdsa)|credentials(?:\.(?:ini|jsonc?|toml|txt|xml|ya?ml))?|.*\.(?:key|pem|pfx|p12|jks|keystore))$|\p{C}").is_match(name);
    }
    if re!(r"(?i)\.(?:key|pem|pfx|p12|crt|tfvars|tfstate|log|db|sqlite|map|class|pyc|jar|wasm|o|so|exe|dll|dylib|zip|gz|tar|pdf|svg|png|jpe?g|gif|woff2?|mp[34])$").is_match(name){return true}
    if mode == Mode::Coverage {
        return name.is_empty()
            || name.starts_with('.')
            || matches!(
                lower.as_str(),
                "node_modules"
                    | "vendor"
                    | "third_party"
                    | "dist"
                    | "venv"
                    | "__pycache__"
                    | "_apalache-out"
            )
            || top && name == "coverage"
            || re!(r"(?i)\.(?:generated|min)\.").is_match(name);
    }
    name.starts_with('.')&&!HIDDEN.contains(&name)||IGNORED.contains(&lower.as_str())||re!(r"(?i)[\x00-\x1f\x7f-\x9f\u202a-\u202e\u2066-\u2069]|(?:^|[-_.])(?:secrets?|credentials?|passwords?|tokens?|private[-_]?keys?|id_rsa|id_ed25519|env|generated|min)(?:[-_.]|$)").is_match(name)
}
pub(super) fn walk(root: &Path, start: &str, mode: Mode, mut budget: usize) -> (Vec<String>, bool) {
    let mut partial = false;
    let mut files = vec![];
    let mut stack = vec![(start.to_owned(), 0)];
    while let Some((dir, depth)) = stack.pop() {
        if depth > 30 && mode != Mode::Discover {
            partial = true;
            continue;
        }
        let Ok(entries) = fs::read_dir(root.join(&dir)) else {
            partial = true;
            continue;
        };
        let mut dirs = vec![];
        let mut group = vec![];
        for entry in entries {
            if budget == 0 {
                partial = true;
                break;
            }
            budget -= 1;
            let Ok(entry) = entry else {
                partial = true;
                continue;
            };
            let name = entry.file_name().to_string_lossy().into_owned();
            if skip(&name, dir.is_empty(), mode) {
                continue;
            }
            let path = if dir.is_empty() {
                name
            } else {
                format!("{dir}/{name}")
            };
            if mode == Mode::Discover && path.len() > 512 {
                partial = true;
                continue;
            }
            match entry.file_type() {
                Ok(t) if t.is_file() => group.push(path),
                Ok(t) if t.is_dir() => dirs.push((path, depth + 1)),
                Err(_) => partial = true,
                _ => (),
            }
        }
        if budget == 0 && partial && mode != Mode::Discover {
            break;
        }
        files.extend(group);
        dirs.sort();
        stack.extend(dirs.into_iter().rev());
    }
    files.sort();
    (files, partial)
}
pub(super) fn open(path: &Path) -> std::io::Result<fs::File> {
    let mut opts = fs::OpenOptions::new();
    opts.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK);
    }
    opts.open(path)
}
fn sample(
    root: &Path,
    f: &str,
    limit: usize,
    partial: &mut bool,
    inventory: bool,
) -> (String, usize) {
    let mut data = vec![];
    if limit == 0
        || !local(root, f)
        || open(&root.join(f))
            .and_then(|x| x.take((limit + 1) as u64).read_to_end(&mut data))
            .is_err()
    {
        *partial = true;
        return (String::new(), 0);
    }
    let n = data.len();
    if data.contains(&0) {
        return (String::new(), n);
    }
    if n > limit {
        *partial = true;
        if !inventory {
            data.truncate(data[..limit].iter().rposition(|&b| b == b'\n').unwrap_or(0))
        }
    }
    (String::from_utf8_lossy(&data).into_owned(), n)
}
pub(super) fn name(f: &str) -> &str {
    f.rsplit('/').next().unwrap_or("")
}
pub(super) fn ext(f: &str) -> &str {
    Path::new(f)
        .extension()
        .and_then(|x| x.to_str())
        .unwrap_or("")
}
fn parent(f: &str) -> &str {
    f.rsplit_once('/').map(|x| x.0).unwrap_or(".")
}
fn manifest(n: &str) -> bool {
    re!(r"(?i)^(?:package\.json|cargo\.toml|go\.mod|pyproject\.toml|setup\.py|requirements\.txt|pom\.xml|build\.gradle(?:\.kts)?|gemfile|mix\.exs|package\.swift|composer\.json|makefile|cmakelists\.txt|build\.zig|pubspec\.yaml|.+\.(?:sln|csproj|fsproj|cabal))$").is_match(n)
}
fn category(f: &str) -> Vec<&'static str> {
    let n = name(f);
    // Specify manages its tool installer like the formal/specify launcher.
    if f == crate::common::TOOLS_SCRIPT || f.ends_with(&format!("/{}", crate::common::TOOLS_SCRIPT))
    {
        return vec![];
    }
    if re!(r"(?i)\.(?:lockb|lockfile|resolved|webp|avif|heic|ico|bmp|tiff?|ttf|otf|eot|m4[av]|mov|webm|wav|ogg|flac)$").is_match(n){return vec![]}
    if re!(r"(?i)(?:^|/)(?:\.github/workflows/|\.circleci/|\.gitlab-ci\.yml$|\.travis\.yml$|Jenkinsfile$|azure-pipelines\.ya?ml$|bitbucket-pipelines\.yml$)").is_match(f){return vec!["ci"]}
    if manifest(n) {
        return vec!["manifests"];
    }
    if re!(r"(?i)\.tap$|^(?:junit|test[-_.]|testresults).*\.xml$").is_match(n) {
        return vec!["reports"];
    }
    if re!(r"(?i)^(?:readme|changelog)$|\.(?:mdx?|rst|adoc|txt|feature)$").is_match(n) {
        let mut categories = vec!["docs"];
        if re!(r"(?i)(?:^|/)(?:adrs?|decisions?|rfcs?|product-direction)(?:[-./_]|$)").is_match(f) {
            categories.push("decisions")
        }
        if re!(r"(?i)(?:^|/)(?:specs?|requirements?|contracts?)(?:[-./_]|$)|\.feature$").is_match(f)
        {
            categories.push("specs")
        }
        return categories;
    }
    if re!(r"(?i)^(?:openapi|swagger|asyncapi)\.(?:json|ya?ml)$|\.(?:graphql|proto)$").is_match(n) {
        return vec!["specs"];
    }
    if re!(r"(?i)(?:^|/)\.ael/.+\.k$|\.(?:lean|qnt|tla|dfy|als|smt2|bpl|fst|ivy|v|thy|agda|idr|why|mlw|pml|prism)$").is_match(f){return vec!["proofs"]}
    if re!(r"(?i)\.(?:json[5l]?|ya?ml|toml|lock|ini|cfg|csv|tsv|dat|bin|xml|html|css|properties|mod|sum|itf|kdl)$").is_match(n)||ext(n).is_empty()&&!re!(r"(?:^|/)(?:bin|scripts)/").is_match(f){return vec![]}
    if re!(r"(?:^|/)(?:tests?|spec|__tests__|integration-tests|e2e|fixtures?|__fixtures__|__mocks__)/|(?:^|[/._-])(?:tests?|spec|e2e)(?:[._-]|$)|(?:Tests?|Spec)\.[a-z]+$").is_match(f){vec!["tests"]}else{vec!["sources"]}
}
pub(super) fn production(f: &str) -> bool {
    !f.split('/')
        .enumerate()
        .any(|(i, p)| skip(p, i == 0, Mode::Coverage))
        && category(&re!(r"(^|/)src/spec/").replace_all(f, "${1}src/")).contains(&"sources")
}
fn scope(path: &str) -> Value {
    json!({
        "path": path,
        "files": [],
        "sources": [],
        "tests": [],
        "proofs": [],
        "reports": [],
        "manifests": [],
        "ci": [],
        "docs": [],
        "decisions": [],
        "specs": [],
        "languages": [],
        "entryPoints": [],
        "telemetry": [],
        "gaps": [],
        "maturity": "empty"
    })
}
fn finish(v: &mut Value) {
    let mut labels = BTreeSet::new();
    for k in ["sources", "tests", "proofs"] {
        for f in vals(&v[k]) {
            let e = ext(f).to_lowercase();
            labels.insert(match languages(&e) {
                "" if f.contains(".ael/") => "AEL".to_owned(),
                "" if e.is_empty() => "unknown".into(),
                "" => e,
                l => l.into(),
            });
        }
    }
    v["languages"] = json!(labels);
    let has = |k: &str| !arr(&v[k]).is_empty();
    let (test, formal, src, spec, report) = (
        has("tests"),
        has("proofs"),
        has("sources"),
        has("specs"),
        has("reports"),
    );
    v["maturity"] = json!(match (formal, test) {
        (true, true) => "mixed",
        (true, false) => "formal",
        (_, true) => "tested",
        _ if src || spec || report || has("manifests") || has("decisions") => "unverified",
        _ => "empty",
    });
    for (cond, gap) in [
        (
            src && !test,
            "No local test files found. Check shared suites.",
        ),
        (
            test && !report,
            "Locate JUnit or TAP evidence for the relevant tests.",
        ),
        (
            formal,
            "Trace each contract or model to the production path and check the integration.",
        ),
        (
            src && !spec,
            "Identify intended behavior and find or write a requirement.",
        ),
        (
            v["maturity"] == "empty",
            "Start with one intended behavior and a failing example.",
        ),
    ] {
        if cond {
            push(&mut v["gaps"], gap)
        }
    }
}
pub(super) fn normalized(f: &str) -> Option<String> {
    let mut parts = vec![];
    for p in f.split('/') {
        match p {
            "" | "." => (),
            ".." => {
                parts.pop()?;
            }
            _ => parts.push(p),
        }
    }
    Some(parts.join("/"))
}
fn candidate(kind: &str, file: &str, line: &str) -> Value {
    let (priority, hypothesis) = match kind {
        "fix" => (5, "Should this fix be preserved as a regression property?"),
        "contract" => (4, "Is this contract required at the application boundary?"),
        "assertion" => (3, "Must this assertion hold for every reachable state?"),
        "test" => (
            1,
            "Should the tested example generalize to all inputs satisfying its assumptions?",
        ),
        _ if re!(r"(?i)\b(?:null|nil|none|undefined)\b").is_match(line) => {
            (2, "Must missing inputs take a distinct path?")
        }
        _ if re!(r"(?i)\b(?:len|length|size|count|empty)\b").is_match(line) => {
            (2, "Does the size check define a required limit?")
        }
        _ if line.contains(['<', '>']) => (
            2,
            "Which side of this threshold should include the boundary value?",
        ),
        _ => (2, "Must the two outcomes of this condition stay distinct?"),
    };
    json!({"status":"inferred","kind":kind,"file":file,"priority":priority,"hypothesis":hypothesis,"review":reviews(kind)})
}
pub fn inventory(root: &Path) -> Value {
    let (files, paths_partial) = walk(root, "", Mode::Inventory, 20000);
    let mut partial = paths_partial;
    let mut budget: usize = 16 << 20;
    let roots: HashSet<_> = files
        .iter()
        .filter(|f| manifest(name(f)))
        .map(|f| parent(f))
        .collect();
    let known: HashSet<_> = files.iter().map(String::as_str).collect();
    let mut subs = json!({});
    let mut all = scope(".");
    let mut imports = vec![];
    let mut candidates = vec![];
    let mut eligible = HashSet::new();
    for f in &files {
        let mut path = parent(f);
        while path != "." && !roots.contains(path) {
            path = parent(path)
        }
        if path == "." {
            let parts: Vec<_> = f.split('/').collect();
            if parts.len() >= 3
                && matches!(
                    parts[0],
                    "packages" | "apps" | "services" | "modules" | "src" | "lib" | "examples"
                )
            {
                path = &f[..parts[0].len() + 1 + parts[1].len()]
            } else if parts.len() > 1 && !roots.contains(".") {
                path = parts[0]
            }
        }
        if subs[path].is_null() {
            subs[path] = scope(path)
        }
        let mut record = |k: &str| {
            push(&mut all[k], f.as_str());
            push(&mut subs[path][k], f.as_str());
        };
        record("files");
        let cats = category(f);
        for k in &cats {
            record(k)
        }
        let test = cats.contains(&"tests");
        if !test && !cats.contains(&"sources") {
            continue;
        }
        eligible.insert(f.as_str());
        let (text, n) = sample(root, f, budget.min(128 << 10), &mut partial, true);
        budget = budget.saturating_sub(n);
        let mut seen = HashSet::new();
        for m in re!(r#"(?:\bfrom|\bimport|\brequire|#include)\s{0,32}\(?\s{0,32}['"]([.]{1,2}/[^\r\n'"]{1,256})['"]"#).captures_iter(&text){
let Some(p)=normalized(&format!("{}/{}",parent(f),&m[1]))else{continue};
if let Some(to)=[p.clone(),format!("{}.ts",p.trim_end_matches(".js")),format!("{p}.ts"),format!("{p}.js"),format!("{p}/index.ts"),format!("{p}/index.js")].into_iter().find(|p|known.contains(p.as_str())){if imports.len()>=20000{partial=true;break}
if &to!=f&&seen.insert(to.clone()){imports.push(json!({"from":f,"to":to}))}}}
        let mut seen = HashSet::new();
        let mut telemetry = None;
        for (i, l) in text.lines().enumerate() {
            let l = l.trim_start();
            if re!(r"(?i)\b(log(?:ger|ging)?|metrics?|tracing|telemetry|tracer|prometheus|opentelemetry|statsd|audit)[.:!(]|\b(console\.(log|error|warn)|start_span|startSpan|recordException)\(").is_match(l)
                && seen.insert("telemetry") {
                let lead = json!({"file": f, "line": i+1, "test": test});
                telemetry=Some(lead);
            }
            let contract = re!(r"(?i)^(?:(?://@|#@)\s*contract|(?:(?://@|#@)\s*)?(?:requires|ensures|invariant|precondition|postcondition))\s").is_match(l);
            let kind = if contract {
                "contract"
            } else if re!(r"^(?:assert\w*|debug_assert\w*|expect|check)\b").is_match(l) {
                "assertion"
            } else if re!(r"^(?:if|unless|guard)\b").is_match(l) {
                "guard"
            } else if test
                && re!(r"(?i)^(?:test|it|scenario|@Test|def test\w*|func Test\w*|fn test\w*)\b")
                    .is_match(l)
            {
                "test"
            } else {
                continue;
            };
            if seen.insert(kind) {
                let mut c = candidate(kind, f, l);
                c["line"] = json!(i + 1);
                candidates.push(c)
            }
        }
        if !test
            && (re!(r"(?i)^(?:main|index|cli|app|server|__main__)\.").is_match(name(f))
                || text.starts_with("#!")
                || re!(r#"\b(?:func|fn|int|void)\s+main\s*\(|__name__\s*==\s*['"]__main__['"]"#)
                    .is_match(&text))
        {
            record("entryPoints")
        }
        if f.ends_with(".rs") && re!(r"(?m)^[ \t]*verus!\s*[{(]").is_match(&text)
            || re!(r"(?m)^[ \t]*//@[ \t]*(?:contract|requires|ensures)\b").is_match(&text)
        {
            record("proofs")
        }
        if let Some(lead) = telemetry {
            push(&mut all["telemetry"], lead.clone());
            push(&mut subs[path]["telemetry"], lead);
        }
    }
    finish(&mut all);
    let mut scopes = vec![];
    for (_, mut v) in subs.as_object().unwrap().clone() {
        finish(&mut v);
        scopes.push(v)
    }
    if !eligible.is_empty() {
        let history = git(
            root,
            &[
                "log",
                "-40",
                "--relative",
                "--no-renames",
                "--no-ext-diff",
                "--no-textconv",
                "--format=%x00%H%x00%s",
                "--name-only",
                "-z",
                "--",
                ".",
            ],
        )
        .unwrap_or_default();
        let mut fixes = HashSet::new();
        for record in history.split("\0\0") {
            let mut parts = record.trim_start_matches('\0').split('\0');
            let hash = parts.next().unwrap_or("");
            if !re!("^[a-f0-9]{40,64}$").is_match(hash)
                || !re!(r"(?i)\b(?:fix(?:es|ed)?|bugfix|regression|revert)\b")
                    .is_match(parts.next().unwrap_or(""))
            {
                continue;
            }
            for p in parts {
                let f = p.trim_start_matches('\n');
                if fixes.len() < 10 && eligible.contains(f) && fixes.insert(f) {
                    let mut c = candidate("fix", f, "");
                    c["commit"] = json!(hash);
                    candidates.push(c)
                }
            }
        }
    }
    candidates.sort_by_key(|c| std::cmp::Reverse(c["priority"].as_i64()));
    let mut counts = BTreeMap::new();
    candidates.retain(|c| {
        let n = counts.entry(s(&c["kind"]).to_owned()).or_insert(0);
        *n += 1;
        *n <= 20
    });
    let existing = all["maturity"] != "empty";
    merge(
        &mut all,
        json!({
            "existing": existing,
            "imports": imports,
            "subsystems": scopes,
            "candidates": candidates,
            "pathsTruncated": paths_partial,
            "truncated": partial
        }),
    );
    let rows = super::linters::linters(root, &all);
    for gap in super::linters::linter_gaps(&rows) {
        push(&mut all["gaps"], gap)
    }
    all["linters"] = rows;
    all
}
fn classify(f: &str) -> Option<Value> {
    let lower = f.to_lowercase();
    let n = name(&lower);
    let e = ext(n);
    let mut lang = language(e);
    let stem = Path::new(f).file_stem()?.to_str()?;
    let ci = re!(
        r"(?:\.github/workflows/|(?:^|/)\.circleci/|(?:^|/)(?:\.gitlab-ci\.ya?ml|azure-pipelines\.ya?ml|jenkinsfile|\.travis\.ya?ml)$)"
    );
    let spec_dir = parent(&lower).split('/').any(|p| {
        matches!(p, "openspec" | "spec" | "specs" | "specifications") || p.ends_with(".spec")
    });
    let test_dir = parent(&lower)
        .split('/')
        .any(|p| matches!(p, "test" | "tests" | "__tests__" | "testing"));
    let test_name =
        re!(r"^(?:test_|[Tt]est[A-Z])|(?:[_.-](?:tests?|spec)|[A-Z][a-z0-9]*(?:Tests?|Spec))$");
    let stem_lower = stem.to_lowercase();
    let named_spec = matches!(
        stem_lower.as_str(),
        "spec" | "specification" | "requirements"
    );
    let named_test =
        matches!(stem_lower.as_str(), "test" | "tests" | "spec") || test_name.is_match(stem);
    let kind = if ci.is_match(&lower) {
        lang = "";
        "ci"
    } else if MANIFESTS.contains(&n) || matches!(e, "csproj" | "fsproj" | "vbproj" | "sln") {
        lang = "";
        "manifest"
    } else if !proof_language(e).is_empty() {
        lang = proof_language(e);
        "formal"
    } else if lower
        .split('/')
        .any(|p| matches!(p, ".ael" | "formal" | "proofs"))
        || n.ends_with(".itf.json")
    {
        "formal"
    } else if lang.is_empty()
        && (named_spec
            || spec_dir
                && matches!(
                    e,
                    "md" | "rst" | "adoc" | "txt" | "yaml" | "yml" | "json" | "toml" | "feature"
                ))
    {
        "spec"
    } else if matches!(e, "md" | "mdx" | "rst" | "adoc" | "org" | "txt")
        || matches!(n, "readme" | "license" | "changelog")
    {
        "doc"
    } else if e == "feature" || !lang.is_empty() && (test_dir || named_test) {
        "test"
    } else if !lang.is_empty() {
        "source"
    } else {
        return None;
    };
    Some(clean(
        json!({"path":f,"kind":kind,"language":(!lang.is_empty()).then_some(lang)}),
    ))
}
fn safe(label: &str) -> bool {
    re!(r"^[\p{L}\p{M}\p{N} ._,!?()'-]{1,100}$").is_match(label)&&!re!(r"(?i)(?:\b(?:bearer|password|passphrase|private[-_ ]key|api[-_ ]key)\b|(?:[a-z]{2,}_)?[a-z0-9]{28,}|\b(?:ghp_|github_pat_|sk_live_|AKIA)[a-z0-9_-]+)").is_match(label)
}
fn evidence<'a>(kind: &str, line: &'a str, prev: &str) -> Option<(&'static str, &'a str)> {
    if line.len() > 400 {
        return None;
    }
    let t = line.trim();
    let label = |r: &Regex| r.captures(t)?.get(1).map(|x| x.as_str());
    if matches!(kind, "spec" | "doc") {
        let n=label(re!(r"(?i)^(?:#{1,6}\s+(?:requirement|scenario):\s*|(?:[-*]\s+)?(?:behavior|invariant|rule|scenario):\s*)(.+)$")).or_else(||if kind=="spec"{label(re!(r"^-\s+id:\s*([\w.-]+)\s*$"))}else{None})?;
        return safe(n).then_some(("requirement", n));
    }
    if kind == "formal"
        && let Some(n)=label(re!(r"(?i)^(?:(?:pub|private|protected)\s+)?(?:invariant|theorem|lemma|property|temporal)\s+([\w.]+)\b")).or_else(||label(re!(r"^(?:pure\s+)?(?:val|def)\s+((?:always|eventually|invariant|never|safe|valid)\w*)\s*="))).filter(|x|safe(x)){return Some(("formal",n))}
    let annotation = matches!(prev.trim(), "#[test]" | "@Test" | "@ParameterizedTest");
    if (kind == "test" || annotation)
        && let Some(n) = label(re!(
            r"^(?:(?:async\s+)?(?:def|fn|func|function)|(?:public\s+)?(?:void|fun))\s+(\w+)\s*\("
        ))
        .filter(|n| annotation || re!(r"(?:^[Tt]est|_test$)").is_match(n))
        .or_else(|| {
            label(re!(
                r#"^(?:test|it|t\.Run|test\.it)\s*\(\s*['"`]([^'"`]+)['"`]"#
            ))
        })
    {
        return Some(("test", if safe(n) { n } else { "[redacted test name]" }));
    }
    if matches!(kind, "source" | "test" | "formal") {
        let n = label(re!(
            r"^(assert(?:_\w+|\.\w+)?|debug_assert(?:_\w+)?|expect|require\.\w+|t\.(?:Fatalf?|Errorf?)|ASSERT_\w+|CHECK(?:_\w+)?)\b[!(\s]"
        ))?;
        return safe(n).then_some(("assertion", n));
    }
    None
}
pub fn discover(root: &Path, opts: &Value) -> Res {
    let root = root.canonicalize().map_err(|e| e.to_string())?;
    let root = root.as_path();
    if !root.is_dir() {
        return Err("Discovery root must be a directory.".into());
    }
    let area_error =
        "Discovery area must be a file or directory within the eligible repository paths.";
    let mut input = Path::new(s(&opts["area"]));
    if input.is_absolute() {
        input = input.strip_prefix(root).map_err(|_| area_error)?
    }
    let area = normalized(input.to_str().ok_or(area_error)?).ok_or(area_error)?;
    let excluded = |f: &str| f.split('/').any(|p| skip(p, false, Mode::Discover));
    if area.len() > 512 || excluded(&area) {
        return Err(area_error.into());
    }
    let deep = opts["deep"] == true;
    let base = opts["base"].as_str();
    let changed = opts["changed"] == true || base.is_some();
    let mut comparison = None;
    let limit = if deep { 8000 } else { 2000 };
    let mut partial = false;
    let mut files = vec![];
    let mut deleted = vec![];
    let mut counts = BTreeMap::new();
    let typ = if area.is_empty() {
        "directory"
    } else {
        location(root, &area)
    };
    let list = if changed {
        if git(root, &["rev-parse", "--is-inside-work-tree"]).is_none_or(|v| v.trim() != "true") {
            return Err("Changed discovery requires a Git worktree.".into());
        }
        comparison = revision(root, "HEAD");
        if let Some(base) = base {
            let sha = revision(root, base).ok_or("Discovery base must resolve to a Git commit.")?;
            comparison = Some(
                git(root, &["merge-base", &sha, "HEAD"])
                    .ok_or("Discovery base and HEAD must have a common ancestor.")?
                    .trim()
                    .to_owned(),
            )
        }
        let error = "Git could not enumerate changed paths for discovery.";
        let mut paths = diff(root, comparison.as_deref().unwrap_or("--cached")).ok_or(error)?;
        if comparison.is_none() {
            paths.extend(diff(root, "").ok_or(error)?)
        }
        let mut paths: Vec<_> = paths
            .into_iter()
            .filter(|f| area.is_empty() || *f == area || f.starts_with(&format!("{area}/")))
            .collect();
        paths.sort();
        paths
    } else if typ == "file" {
        vec![area.clone()]
    } else if typ == "directory" {
        let (paths, p) = walk(root, &area, Mode::Discover, limit * 10);
        partial = p;
        paths
    } else {
        vec![]
    };
    if typ == "invalid" || typ == "missing" && list.is_empty() {
        return Err(
            "Discovery area must be an eligible file or directory in the selected scope.".into(),
        );
    }
    for f in list {
        if excluded(&f) {
            continue;
        }
        let typ = if changed { location(root, &f) } else { "file" };
        let classified = classify(&f);
        if typ != "missing" && (typ != "file" || classified.is_none()) {
            continue;
        }
        if f.len() > 512 || files.len() + deleted.len() >= limit {
            partial = true;
            continue;
        }
        if typ == "missing" {
            deleted.push(f)
        } else if let Some(file) = classified {
            if let Some(l) = file["language"].as_str() {
                *counts.entry(l.to_owned()).or_insert(0) += 1
            }
            files.push(file)
        }
    }
    let languages = counts
        .into_iter()
        .map(|(l, n)| json!({"name":l,"files":n}))
        .collect::<Vec<_>>();
    let mut candidates = vec![];
    let factor = if deep { 3 } else { 1 };
    for (kind, budget, max) in [
        ("spec", 24, 28),
        ("formal", 24, 22),
        ("test", 48, 35),
        ("source", 48, 25),
        ("doc", 12, 10),
    ] {
        let end = candidates.len() + max * factor;
        for (i, file) in files.iter().filter(|v| v["kind"] == kind).enumerate() {
            if i >= budget * factor || candidates.len() == end {
                partial = true;
                break;
            }
            let path = s(&file["path"]);
            let (text, _) = sample(
                root,
                path,
                if deep { 65536 } else { 16384 },
                &mut partial,
                false,
            );
            let mut prev = "";
            let mut items = vec![];
            for (index, line) in text.lines().enumerate() {
                if let Some((k, label)) = evidence(kind, line, prev) {
                    items.push((k, label, index + 1))
                }
                prev = line;
            }
            items.sort_by_key(|x| x.0 == "assertion");
            for (j, (k, label, line)) in items.into_iter().enumerate() {
                if j >= if deep { 24 } else { 3 } || candidates.len() == end {
                    partial = true;
                    break;
                }
                candidates.push(json!({
                    "kind": k,
                    "evidence": label,
                    "path": path,
                    "line": line,
                    "falsification": probes(k),
                    "status": "unconfirmed"
                }))
            }
        }
    }
    Ok(json!({"root": root,
            "scope": clean(json!({"area": (!area.is_empty()).then_some(area),
            "base": base,
            "comparisonCommit": comparison,
            "changed": changed,
            "deep": deep})),
            "files": files,
            "languages": languages,
            "deleted": deleted,
            "candidates": candidates,
            "truncated": partial}))
}
