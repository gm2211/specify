//! Linter setup per language. Specify does not run linters or read their output: agents read the
//! output. This module only finds production languages whose linter is missing or never run, and
//! names how each language encodes a project property as an AST-based rule.
use super::*;

struct Rule {
    languages: &'static [&'static str],
    tool: &'static str,
    configs: &'static [&'static str],
    /// Text that marks a linter in a manifest or build file.
    declared: &'static str,
    /// Text that marks the linter running in CI, a hook or a script they call.
    runs: &'static str,
    setup: &'static str,
    /// How to encode a project property as an AST-based rule in this language.
    rules: &'static str,
}
const RULES: &[Rule] = &[
    Rule {
        languages: &["JavaScript", "TypeScript", "Vue", "Svelte"],
        tool: "ESLint, Biome or Oxlint",
        configs: &[
            "eslint.config.js",
            "eslint.config.mjs",
            "eslint.config.cjs",
            "eslint.config.ts",
            "eslint.config.mts",
            ".eslintrc",
            ".eslintrc.js",
            ".eslintrc.cjs",
            ".eslintrc.json",
            ".eslintrc.yml",
            ".eslintrc.yaml",
            "biome.json",
            "biome.jsonc",
            ".oxlintrc.json",
        ],
        declared: r#""eslintConfig"|"eslint"\s*:|"@biomejs/biome"\s*:|"oxlint"\s*:|"lint"\s*:\s*\{"#,
        runs: r"\b(?:eslint|oxlint|biome\s+(?:check|lint|ci)|deno\s+lint)\b",
        setup: "Run `npm init @eslint/config@latest`, then `npx eslint .`.",
        rules: "ESLint `no-restricted-syntax` selectors or a local plugin rule tested with RuleTester",
    },
    Rule {
        languages: &["Python"],
        tool: "Ruff, Pylint or Flake8",
        configs: &[
            "ruff.toml",
            ".ruff.toml",
            ".flake8",
            ".pylintrc",
            "pylintrc",
        ],
        declared: r"\[tool\.(?:ruff|pylint|flake8)|\[flake8\]|\[pylint",
        runs: r"\b(?:ruff|pylint|flake8)\b",
        setup: "Add `[tool.ruff]` to pyproject.toml and run `ruff check`.",
        rules: "Ruff `flake8-tidy-imports.banned-api`, or a Pylint or Flake8 plugin with fixture tests",
    },
    Rule {
        languages: &["Rust"],
        tool: "Clippy",
        configs: &["clippy.toml", ".clippy.toml"],
        declared: r"\[(?:workspace\.)?lints\.clippy\]",
        runs: r"\bclippy\b",
        setup: "Run `cargo clippy --all-targets -- -D warnings`.",
        rules: "Clippy `disallowed-methods` and `disallowed-types` in clippy.toml, or a Dylint library",
    },
    Rule {
        languages: &["Go"],
        tool: "golangci-lint, staticcheck or go vet",
        configs: &[
            ".golangci.yml",
            ".golangci.yaml",
            ".golangci.toml",
            ".golangci.json",
            "staticcheck.conf",
        ],
        declared: r"$^",
        runs: r"\b(?:golangci-lint|staticcheck|go\s+vet)\b",
        setup: "Add `.golangci.yml` and run `golangci-lint run`.",
        rules: "a go/analysis analyzer loaded as a golangci-lint module plugin, or ruleguard through gocritic",
    },
    Rule {
        languages: &["Java", "Groovy"],
        tool: "Checkstyle, PMD, SpotBugs or Error Prone",
        configs: &[
            "checkstyle.xml",
            "config/checkstyle/checkstyle.xml",
            "pmd.xml",
            "ruleset.xml",
        ],
        declared: r"(?i)checkstyle|\bpmd\b|spotbugs|errorprone|error_prone",
        runs: r"(?i)\b(?:checkstyle\w*|pmd\w*|spotbugs\w*)\b",
        setup: "Add the Checkstyle or PMD plugin to Gradle or Maven and run it in `check`.",
        rules: "an Error Prone BugPattern, a PMD XPath rule or ArchUnit tests",
    },
    Rule {
        languages: &["Kotlin"],
        tool: "detekt or ktlint",
        configs: &["detekt.yml", "config/detekt/detekt.yml"],
        declared: r"(?i)detekt|ktlint",
        runs: r"(?i)\b(?:detekt\w*|ktlint\w*)\b",
        setup: "Add the detekt Gradle plugin and run `./gradlew detekt`.",
        rules: "a detekt custom rule or Konsist tests",
    },
    Rule {
        languages: &["Scala"],
        tool: "Scalafix or WartRemover",
        configs: &[".scalafix.conf"],
        declared: r"(?i)scalafix|wartremover",
        runs: r"(?i)\bscalafix\w*\b",
        setup: "Add sbt-scalafix with `.scalafix.conf` and run `sbt scalafixAll --check`.",
        rules: "a Scalafix rule",
    },
    Rule {
        languages: &["C#", "F#", "Visual Basic"],
        tool: ".NET analyzers",
        configs: &[],
        declared: r"<AnalysisLevel>|<EnforceCodeStyleInBuild>\s*true|dotnet_diagnostic\.",
        runs: r"\bdotnet\s+format\b|-warnaserror|TreatWarningsAsErrors",
        setup: "Set `<AnalysisLevel>latest-recommended</AnalysisLevel>` and \
                `<EnforceCodeStyleInBuild>true</EnforceCodeStyleInBuild>` in Directory.Build.props.",
        rules: "a Roslyn analyzer, or BannedApiAnalyzers with BannedSymbols.txt",
    },
    Rule {
        languages: &["Swift"],
        tool: "SwiftLint",
        configs: &[".swiftlint.yml", ".swiftlint.yaml"],
        declared: r"SwiftLint",
        runs: r"(?i)\bswiftlint\b",
        setup: "Add `.swiftlint.yml` and run `swiftlint --strict`.",
        rules: "a SwiftLint rule built on SwiftSyntax (regex `custom_rules` miss structure)",
    },
    Rule {
        languages: &["Ruby"],
        tool: "RuboCop or Standard",
        configs: &[".rubocop.yml", ".standard.yml"],
        declared: r#"(?i)gem\s+["'](?:rubocop|standard)"#,
        runs: r"\b(?:rubocop|standardrb)\b",
        setup: "Add `rubocop` to the Gemfile with `.rubocop.yml` and run `bundle exec rubocop`.",
        rules: "a RuboCop cop using NodePattern",
    },
    Rule {
        languages: &["PHP"],
        tool: "PHPStan, Psalm or PHP_CodeSniffer",
        configs: &[
            "phpstan.neon",
            "phpstan.neon.dist",
            "phpstan.dist.neon",
            "psalm.xml",
            "psalm.xml.dist",
            "phpcs.xml",
            "phpcs.xml.dist",
            ".phpcs.xml",
        ],
        declared: r#""(?:phpstan/phpstan|vimeo/psalm|squizlabs/php_codesniffer)""#,
        runs: r"\b(?:phpstan|psalm|phpcs)\b",
        setup: "Add `phpstan/phpstan` with `phpstan.neon` and run `vendor/bin/phpstan analyse`.",
        rules: "a PHPStan rule",
    },
    Rule {
        languages: &["C", "C++", "Objective-C", "Objective-C++"],
        tool: "clang-tidy or cppcheck",
        configs: &[".clang-tidy"],
        declared: r"CMAKE_CXX_CLANG_TIDY|CMAKE_C_CLANG_TIDY",
        runs: r"\b(?:clang-tidy|run-clang-tidy|cppcheck)\b",
        setup: "Add `.clang-tidy` and run `run-clang-tidy -p build`.",
        rules: "a clang-tidy check or a clang-query matcher",
    },
    Rule {
        languages: &["Shell"],
        tool: "ShellCheck",
        configs: &[".shellcheckrc"],
        declared: r"$^",
        runs: r"(?i)\bshellcheck\b",
        setup: "Run `shellcheck` on every script.",
        rules: "ast-grep or Semgrep rules",
    },
    Rule {
        languages: &["Elixir"],
        tool: "Credo",
        configs: &[".credo.exs"],
        declared: r":credo\b",
        runs: r"\bcredo\b",
        setup: "Add `{:credo, only: [:dev, :test]}` to mix.exs and run `mix credo --strict`.",
        rules: "a Credo check",
    },
    Rule {
        languages: &["Dart"],
        tool: "the Dart analyzer",
        configs: &["analysis_options.yaml"],
        declared: r"\b(?:flutter_)?lints\s*:",
        runs: r"\b(?:dart|flutter)\s+analyze\b",
        setup: "Add `analysis_options.yaml` and run `dart analyze --fatal-infos`.",
        rules: "a custom_lint rule",
    },
    Rule {
        languages: &["Haskell"],
        tool: "HLint",
        configs: &[".hlint.yaml"],
        declared: r"$^",
        runs: r"\bhlint\b",
        setup: "Run `hlint .`.",
        rules: "HLint hints in .hlint.yaml",
    },
    Rule {
        languages: &["Lua"],
        tool: "luacheck or selene",
        configs: &[".luacheckrc", "selene.toml"],
        declared: r"$^",
        runs: r"\b(?:luacheck|selene)\b",
        setup: "Add `.luacheckrc` and run `luacheck .`.",
        rules: "ast-grep or Semgrep rules",
    },
    Rule {
        languages: &["SQL"],
        tool: "SQLFluff",
        configs: &[".sqlfluff"],
        declared: r"\[tool\.sqlfluff",
        runs: r"\bsqlfluff\b",
        setup: "Add `.sqlfluff` with a dialect and run `sqlfluff lint`.",
        rules: "a SQLFluff plugin rule",
    },
    Rule {
        languages: &["Solidity"],
        tool: "Solhint or Slither",
        configs: &[".solhint.json"],
        declared: r#""solhint"\s*:"#,
        runs: r"\b(?:solhint|slither)\b",
        setup: "Add `.solhint.json` and run `npx solhint 'contracts/**/*.sol'`.",
        rules: "a Slither detector",
    },
    Rule {
        languages: &["Perl"],
        tool: "Perl::Critic",
        configs: &[".perlcriticrc"],
        declared: r"Perl::Critic",
        runs: r"\bperlcritic\b",
        setup: "Add `.perlcriticrc` and run `perlcritic .`.",
        rules: "a Perl::Critic policy",
    },
    Rule {
        languages: &["R"],
        tool: "lintr",
        configs: &[".lintr"],
        declared: r"\blintr\b",
        runs: r"\blintr\b",
        setup: "Add `.lintr` and run `Rscript -e 'lintr::lint_dir()'`.",
        rules: "a lintr linter using XPath over the parse tree",
    },
    Rule {
        languages: &["PowerShell"],
        tool: "PSScriptAnalyzer",
        configs: &["PSScriptAnalyzerSettings.psd1"],
        declared: r"$^",
        runs: r"\bInvoke-ScriptAnalyzer\b",
        setup: "Run `Invoke-ScriptAnalyzer -Recurse -Path .`.",
        rules: "a PSScriptAnalyzer custom rule",
    },
    Rule {
        languages: &["Clojure"],
        tool: "clj-kondo",
        configs: &[".clj-kondo/config.edn"],
        declared: r"clj-kondo",
        runs: r"\bclj-kondo\b",
        setup: "Run `clj-kondo --lint src`.",
        rules: "clj-kondo hooks or `:discouraged-var`",
    },
    Rule {
        languages: &["Erlang"],
        tool: "Elvis",
        configs: &["elvis.config"],
        declared: r"rebar3_lint|elvis",
        runs: r"\b(?:elvis|rebar3\s+lint)\b",
        setup: "Add `rebar3_lint` with `elvis.config` and run `rebar3 lint`.",
        rules: "an Elvis rule",
    },
    Rule {
        languages: &["Elm"],
        tool: "elm-review",
        configs: &["review/src/ReviewConfig.elm"],
        declared: r"$^",
        runs: r"\belm-review\b",
        setup: "Run `npx elm-review init`, then `npx elm-review`.",
        rules: "an elm-review rule",
    },
    Rule {
        languages: &["Nix"],
        tool: "statix or deadnix",
        configs: &["statix.toml"],
        declared: r"$^",
        runs: r"\b(?:statix|deadnix)\b",
        setup: "Run `statix check` and `deadnix --fail`.",
        rules: "ast-grep or Semgrep rules",
    },
];
/// Any language without a dedicated rule.
const FALLBACK: Rule = Rule {
    languages: &[],
    tool: "Semgrep or the language's standard linter",
    configs: &[".semgrep.yml", ".semgrep.yaml", "semgrep.yml"],
    declared: r"$^",
    runs: r"\bsemgrep\b",
    setup: "Run `semgrep scan --config auto --error` or adopt the language's standard linter.",
    rules: "ast-grep or Semgrep rules",
};
/// How a tool's configuration shows a project rule, and the texts a test of such a rule contains.
/// Other tools count only through a `staticRule` in a change review record.
fn project_markers(tool: &str) -> Option<(&'static str, [&'static str; 2])> {
    Some(match tool {
        "ESLint, Biome or Oxlint" => (
            r#"\bno-restricted-(?:syntax|imports|properties|globals)\b|\bnoRestricted\w+|(?:\bfrom|\brequire\()\s*['"]\.{1,2}/[^'"]+\.[cm]?[jt]s['"]"#,
            [
                r"(?i)\b(?:eslint|biome|oxlint)\b",
                r"\bRuleTester\b|\blintText\b|\blintFiles\b|\bnew\s+Linter\b|\bno-restricted-|\bnoRestricted",
            ],
        ),
        "Ruff, Pylint or Flake8" => (
            r"\bbanned-api\b|\bload-plugins\b|\blocal-plugins\b",
            [
                r"\b(?:ruff|pylint|flake8)\b",
                r"\bTID251\b|\bbanned\b|\bCheckerTestCase\b|\bfixtures?\b",
            ],
        ),
        "Clippy" => (
            r"\bdisallowed[-_](?:methods|types|macros)\b",
            [r"\bclippy\b", r"\bdisallowed[-_]"],
        ),
        _ => return None,
    })
}
/// Rule files that change review records name as `staticRule`, with the language of the reviewed
/// path. A record also names the requirement's test.
fn recorded_rules(root: &Path) -> Vec<(&'static str, String)> {
    let cfg = crate::common::config(root).unwrap_or_default();
    let place = cfg["reviewRecords"]
        .as_str()
        .unwrap_or("formal/review.json");
    let mut records = vec![place.to_owned()];
    if let Ok(dir) = fs::read_dir(root.join(place)) {
        records = dir
            .flatten()
            .map(|e| join(place, &e.file_name().to_string_lossy()))
            .filter(|f| f.ends_with(".json"))
            .collect()
    }
    let mut out = vec![];
    for record in records {
        let v: Value = text(root, &record)
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default();
        for row in arr(&v["rows"]) {
            let rule = s(&row["staticRule"]["rule"]);
            if rule != "none" && !s(&row["test"]).is_empty() && text(root, rule).is_some() {
                let lang = language(&ext(name(s(&row["path"]))).to_lowercase());
                out.push((lang, rule.to_owned()))
            }
        }
    }
    out
}
const HOOKS: &[&str] = &[
    "lefthook.yml",
    ".lefthook.yml",
    "lefthook.yaml",
    ".pre-commit-config.yaml",
    ".pre-commit-config.yml",
    ".husky/pre-commit",
    ".husky/pre-push",
    ".githooks/pre-commit",
    ".githooks/pre-push",
    ".git/hooks/pre-commit",
    ".git/hooks/pre-push",
];
const BUILD: &[&str] = &[
    "setup.cfg",
    "tox.ini",
    "Directory.Build.props",
    ".editorconfig",
    "CMakeLists.txt",
    "pubspec.yaml",
    "DESCRIPTION",
];

/// The text without the lines from `specify:begin:boundaries` to `specify:end:boundaries`, which
/// `specify boundaries` generates and which are not project rules.
fn without_generated(t: &str) -> String {
    let mut skip = false;
    let mut out = String::new();
    for line in t.lines() {
        if line.contains("specify:begin:boundaries") {
            skip = true
        }
        if !skip {
            out.push_str(line);
            out.push('\n')
        }
        if line.contains("specify:end:boundaries") {
            skip = false
        }
    }
    out
}

fn text(root: &Path, f: &str) -> Option<String> {
    if f.split('/').any(|p| p == ".." || p.is_empty()) {
        return None;
    }
    let p = root.join(f);
    let meta = fs::metadata(&p).ok()?;
    if !meta.is_file() || meta.len() > 1 << 20 {
        return None;
    }
    fs::read_to_string(p).ok()
}
fn join(dir: &str, f: &str) -> String {
    if dir == "." {
        f.to_owned()
    } else {
        format!("{dir}/{f}")
    }
}

/// Text reachable from CI and hooks: the files themselves, package scripts they call by name,
/// make or just files, and project scripts they execute, followed transitively.
fn enforced_text(root: &Path, dirs: &[String], ci: &[&str]) -> (String, Vec<String>) {
    let mut scripts: Vec<(String, String)> = vec![];
    for d in dirs {
        if let Some(v) = text(root, &join(d, "package.json"))
            .and_then(|t| serde_json::from_str::<Value>(&t).ok())
        {
            for (k, body) in v["scripts"].as_object().into_iter().flatten() {
                scripts.push((k.clone(), s(body).to_owned()))
            }
        }
    }
    let mut queue: Vec<String> = ci.iter().map(|f| f.to_string()).collect();
    queue.extend(HOOKS.iter().map(|f| f.to_string()));
    let mut seen = HashSet::new();
    let mut sources = vec![];
    let mut out = String::new();
    let run = re!(r"\b(?:npm|pnpm|yarn|bun)\s+(?:run\s+|run-script\s+)?([\w:.-]+)");
    let file = re!(
        r"(?:^|[\s'(=])(?:\./)?((?:[\w.-]+/)+[\w.-]+\.(?:sh|bash|mjs|cjs|js|py|ps1)|[\w.-]+\.sh)\b"
    );
    while let Some(item) = queue.pop() {
        if !seen.insert(item.clone()) || seen.len() > 200 {
            continue;
        }
        let body = if let Some(name) = item.strip_prefix("script:") {
            scripts
                .iter()
                .filter(|(k, _)| k == name)
                .map(|(_, b)| b.clone())
                .collect::<Vec<_>>()
                .join("\n")
        } else if let Some(t) = text(root, &item) {
            sources.push(item.clone());
            t
        } else {
            continue;
        };
        for c in run.captures_iter(&body) {
            // `npm test` names the script without `run`.
            queue.push(format!("script:{}", &c[1]));
        }
        for c in file.captures_iter(&body) {
            queue.push(c[1].to_owned())
        }
        if re!(r"\bmake\b").is_match(&body) {
            queue.extend(dirs.iter().map(|d| join(d, "Makefile")))
        }
        if re!(r"\bjust\b").is_match(&body) {
            queue.extend(dirs.iter().map(|d| join(d, "justfile")))
        }
        out.push_str(&body);
        out.push('\n');
    }
    (out, sources)
}

/// One row per production language: whether a linter is configured and whether CI or a hook
/// runs it, with a setup step when it does not.
pub(crate) fn linters(root: &Path, inv: &Value) -> Value {
    let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
    for f in vals(&inv["sources"]) {
        let lang = language(&ext(name(f)).to_lowercase());
        if !lang.is_empty() {
            *counts.entry(lang).or_default() += 1
        }
    }
    if counts.is_empty() {
        return json!([]);
    }
    let mut dirs = vec![".".to_owned()];
    dirs.extend(
        arr(&inv["subsystems"])
            .iter()
            .map(|s| s["path"].as_str().unwrap_or(".").to_owned())
            .filter(|p| p != "."),
    );
    let ci = vals(&inv["ci"]);
    let (enforced, _) = enforced_text(root, &dirs, &ci);
    let mut declared_files: Vec<String> = vals(&inv["manifests"])
        .iter()
        .map(|f| f.to_string())
        .collect();
    for d in &dirs {
        declared_files.extend(BUILD.iter().map(|f| join(d, f)))
    }
    declared_files.sort();
    declared_files.dedup();
    let declared_text: Vec<(String, String)> = declared_files
        .iter()
        .filter_map(|f| Some((f.clone(), text(root, f)?)))
        .collect();
    let recorded = recorded_rules(root);
    let tests = vals(&inv["tests"]);
    let mut rows = vec![];
    for (lang, files) in counts {
        let rule = RULES
            .iter()
            .find(|r| r.languages.contains(&lang))
            .unwrap_or(&FALLBACK);
        let mut evidence: Vec<String> = vec![];
        for d in &dirs {
            for c in rule.configs {
                let f = join(d, c);
                if root.join(&f).is_file() {
                    evidence.push(f)
                }
            }
        }
        let declared = Regex::new(rule.declared).unwrap();
        for (f, t) in &declared_text {
            if declared.is_match(t) && !evidence.contains(f) {
                evidence.push(f.clone())
            }
        }
        let runs = Regex::new(rule.runs).unwrap().is_match(&enforced);
        let status = if runs {
            "enforced"
        } else if !evidence.is_empty() {
            "configured"
        } else {
            "missing"
        };
        // Evidence that project rules exist: a recorded staticRule, or a configured rule that an
        // enforced linter runs together with a test that exercises it.
        let mut project: BTreeSet<String> = recorded
            .iter()
            .filter(|(l, _)| *l == lang)
            .map(|(_, f)| f.clone())
            .collect();
        if runs && let Some((marker, test)) = project_markers(rule.tool) {
            let matches = |f: &str, patterns: &[&str]| {
                text(root, f)
                    .map(|t| without_generated(&t))
                    .is_some_and(|t| patterns.iter().all(|p| Regex::new(p).unwrap().is_match(&t)))
            };
            let configs: Vec<_> = evidence.iter().filter(|f| matches(f, &[marker])).collect();
            if !configs.is_empty() && tests.iter().any(|f| matches(f, &test)) {
                project.extend(configs.into_iter().cloned())
            }
        }
        rows.push(json!({
            "language": lang,
            "files": files,
            "tool": rule.tool,
            "status": status,
            "evidence": evidence,
            "setup": rule.setup,
            "rules": rule.rules,
            "projectRules": project,
        }));
    }
    json!(rows)
}

/// A gap message for each language whose linter is missing or never run.
pub(crate) fn linter_gaps(rows: &Value) -> Vec<String> {
    arr(rows)
        .iter()
        .filter_map(|r| {
            let (lang, n, tool) = (s(&r["language"]), &r["files"], s(&r["tool"]));
            match s(&r["status"]) {
                "missing" => Some(format!(
                    "No linter set up for {lang} ({n} source files). Add {tool}: {} Run it in CI and a hook so agents read its output.",
                    s(&r["setup"])
                )),
                "configured" => Some(format!(
                    "{lang} has linter configuration ({}) but no CI job or hook runs it. Run {tool} in CI and a hook so agents read its output.",
                    vals(&r["evidence"]).join(", ")
                )),
                _ => None,
            }
        })
        .collect()
}

/// Gate problems when `linters.required` is set: every production language needs an enforced
/// linter or a waiver with a reason and reviewer that the base revision already carries.
pub(crate) fn required(root: &Path, cfg: &Value, base: &str) -> (Value, Vec<String>) {
    if cfg["linters"]["required"] != true {
        return (Value::Null, vec![]);
    }
    let rows = inventory(root)["linters"].clone();
    let approved: Vec<Value> = file_at(root, base, "formal/specify.json")
        .and_then(|t| serde_json::from_str::<Value>(&t).ok())
        .map(|v| arr(&v["linters"]["waivers"]).to_vec())
        .unwrap_or_default();
    let mut problems = vec![];
    for row in arr(&rows) {
        if row["status"] == "enforced" {
            continue;
        }
        let lang = s(&row["language"]);
        match arr(&cfg["linters"]["waivers"])
            .iter()
            .find(|w| w["language"] == lang)
        {
            Some(w) if approved.contains(w) => (),
            Some(_) => problems.push(format!(
                "Linters: the {lang} waiver is not approved at {base}. A reviewer must merge it first."
            )),
            None => problems.extend(linter_gaps(&json!([row])).into_iter().map(|g| format!("Linters: {g}"))),
        }
    }
    (rows, problems)
}
