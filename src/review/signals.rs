use regex::Regex;
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::sync::LazyLock;

static HUNK: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^@@ -(\d+)(?:,\d+)? \+(\d+)(?:,\d+)? @@\s*(.*)$").unwrap());

static PATTERNS: LazyLock<Vec<(&'static str, Regex)>> = LazyLock::new(|| {
    [
        (
            "symbol",
            r"^(?:(?:export|default|pub(?:\([^)]*\))?|public|private|protected|internal|open|static|final|override|nonisolated|mutating|async|unsafe|extern|declare|abstract|sealed|suspend)\s+)*(?:fn|func(?:\s*\([^)]*\))?|function\*?|def|class|struct|enum|interface|trait|protocol|actor|extension|type)\s+([A-Za-z_$][\w$]*)",
        ),
        (
            "symbol",
            r"^(?:(?:export|pub(?:\([^)]*\))?|static)\s+)*(?:const|let|var)\s+([A-Za-z_$][\w$]*)[^=;]*=\s*(?:async\s+)?(?:function\b|(?:\([^)]*\)|[\w$]+)\s*=>)",
        ),
        (
            "formal-model",
            r"^(?:(?:pure|noncomputable|private|pub)\s+)*(?:module|action|val|def|theorem|lemma|spec\s+fn|proof\s+fn|invariant|predicate)\s+([A-Za-z_][\w.]*)",
        ),
        (
            "route",
            r#"(?i)(?:\b(?:app|router|server|mux|group|r|api)\s*\.\s*(?:get|post|put|patch|delete|head|options|all|use|route|handle(?:func)?|add_api_route)|\b(?:Route|route|HandleFunc))\s*\(\s*["'`]((?:(?:GET|POST|PUT|PATCH|DELETE|HEAD|OPTIONS)\s+)?/[^"'`]*)["'`]"#,
        ),
        ("cli-option", r#"["'`](--[A-Za-z][\w-]*)["'`]"#),
        (
            "cli-option",
            r#"(?i)\b(?:persistentflags\(\)\.|flags\(\)\.|flag\.)(?:[a-z]+)(?:varp?|p)?\s*\(\s*(?:&[\w.]+\s*,\s*)?"([\w-]+)""#,
        ),
        (
            "ui-action",
            r#"\b(Button|NavigationLink|Menu|onClick|onSubmit|onChange|onPress|onTapGesture|addEventListener)\b(?:\s*\(\s*["'`]([^"'`]+)["'`]|\s*=\s*\{\s*([\w.$]+))?"#,
        ),
        (
            "default",
            r"(?i)\b(default(?:_value|value|_value_t|s|_[\w]+|[A-Z][\w]+)?|fallback)\b",
        ),
        (
            "permission",
            r"(?i)\b((?:require|check)[_A-Za-z]*(?:auth|permission|role)[_A-Za-z]*|auth(?:orize|enticate|entication|orization)?|allow(?:ed)?_?(?:roles?|permissions?)|permissions?|access_?control)\b",
        ),
        (
            "validation",
            r"(?i)\b(validate[\w]*|validation|is_?valid|assert!?|min_?length|max_?length|required|check[\w]*(?:bounds|range))\b",
        ),
    ]
    .into_iter()
    .map(|(kind, pattern)| (kind, Regex::new(pattern).unwrap()))
    .collect()
});

fn candidates(line: &str) -> impl Iterator<Item = (&'static str, &str)> {
    let line = line.trim();
    let is_comment = ["//", "/*", "* ", "# ", "<!--", "-- ", "///"]
        .iter()
        .any(|prefix| line.starts_with(prefix));
    PATTERNS.iter().flat_map(move |(kind, pattern)| {
        pattern
            .captures_iter(if is_comment { "" } else { line })
            .map(move |capture| {
                let symbol = capture
                    .get(3)
                    .or_else(|| capture.get(2))
                    .or_else(|| capture.get(1))
                    .unwrap()
                    .as_str();
                (*kind, symbol)
            })
    })
}

#[derive(Default)]
struct Side<'a> {
    line: usize,
    context: Option<(&'static str, &'a str)>,
}

impl<'a> Side<'a> {
    fn advance(&mut self, line: &'a str) -> Vec<(&'static str, &'a str)> {
        let found: Vec<_> = candidates(line).collect();
        if let Some(declaration) = found
            .iter()
            .copied()
            .find(|(kind, _)| *kind == "symbol" || *kind == "formal-model")
        {
            self.context = Some(declaration);
        } else if line == "}" {
            self.context = None;
        }
        self.line += 1;
        found
    }
}

/// A reviewer may cite either side of a replacement or a deletion.
pub(super) fn changed_line(patch: &str, number: u64) -> bool {
    let mut cursor = None;
    for row in patch.lines() {
        if let Some(h) = HUNK.captures(row) {
            cursor = h[1].parse::<u64>().ok().zip(h[2].parse::<u64>().ok());
        } else if let Some((before, after)) = &mut cursor {
            match row.as_bytes().first() {
                Some(b'-') => {
                    if *before == number {
                        return true;
                    }
                    *before += 1;
                }
                Some(b'+') => {
                    if *after == number {
                        return true;
                    }
                    *after += 1;
                }
                Some(b' ') => {
                    *before += 1;
                    *after += 1;
                }
                _ => (),
            }
        }
    }
    false
}

/// Extracts candidate behavior changes while keeping old and new line numbers independent.
pub(super) fn signals(patch: &str) -> Vec<Value> {
    let mut sides = None;
    let mut output = Vec::new();
    let mut seen = BTreeSet::new();
    for row in patch.lines() {
        if let Some(header) = HUNK.captures(row) {
            let (Ok(base), Ok(head)) = (header[1].parse(), header[2].parse()) else {
                sides = None;
                continue;
            };
            let context = candidates(header.get(3).unwrap().as_str())
                .find(|(kind, _)| *kind == "symbol" || *kind == "formal-model");
            sides = Some((
                Side {
                    line: base,
                    context,
                },
                Side {
                    line: head,
                    context,
                },
            ));
            continue;
        }
        if row.starts_with("diff --git ") {
            sides = None;
        }
        let Some((base, head)) = &mut sides else {
            continue;
        };
        let Some(line) = row.get(1..) else {
            continue;
        };
        let (side_name, side) = match row.as_bytes()[0] {
            b' ' => {
                base.advance(line);
                head.advance(line);
                continue;
            }
            b'-' => ("base", base),
            b'+' => ("head", head),
            _ => continue,
        };
        let number = side.line;
        let context = side.context;
        let found = side.advance(line);
        let contextual = (!line.trim().is_empty() && found.is_empty())
            .then_some(context)
            .flatten();
        for (kind, symbol) in found.into_iter().chain(contextual) {
            if seen.insert((side_name, kind, symbol)) {
                output.push(json!({
                    "kind": kind, "symbol": symbol, "line": number, "side": side_name,
                }));
            }
        }
    }
    output
}

/// Filters paths where a patch might change production behavior or a formal model.
pub(super) fn relevant(path: &str) -> bool {
    let mut parts = path.split('/');
    let Some(file) = parts.next_back() else {
        return false;
    };
    if parts.any(|part| {
        matches!(
            part.to_ascii_lowercase().as_str(),
            ".github"
                | "doc"
                | "docs"
                | "test"
                | "tests"
                | "testing"
                | "__tests__"
                | "spec"
                | "specs"
                | "__snapshots__"
                | "fixtures"
                | "fixture"
                | "testdata"
                | "test_data"
                | "mocks"
                | "__mocks__"
                | "vendor"
                | "node_modules"
                | "generated"
                | "dist"
                | "build"
                | "target"
                | "reports"
                | "coverage"
                | "benchmarks"
                | "benches"
        ) || part.ends_with("Tests")
            || part.ends_with("_tests")
    }) {
        return false;
    }
    let normalized = file.to_ascii_lowercase();
    let Some((stem, extension)) = normalized.rsplit_once('.') else {
        return false;
    };
    if stem.starts_with("test_")
        || file
            .rsplit_once('.')
            .is_some_and(|(stem, _)| stem.ends_with("Tests"))
        || [
            "_test",
            ".test",
            ".spec",
            "_spec",
            ".generated",
            ".g",
            ".min",
            ".snap",
        ]
        .iter()
        .any(|suffix| stem.ends_with(suffix))
        || matches!(
            stem,
            "tests" | "test" | "conftest" | "package-lock" | "changelog" | "release" | "version"
        )
    {
        return false;
    }
    matches!(
        extension,
        "rs" | "swift"
            | "go"
            | "js"
            | "mjs"
            | "cjs"
            | "jsx"
            | "ts"
            | "tsx"
            | "py"
            | "kt"
            | "java"
            | "cs"
            | "rb"
            | "php"
            | "c"
            | "cc"
            | "cpp"
            | "h"
            | "hpp"
            | "vue"
            | "svelte"
            | "sh"
            | "bash"
            | "sql"
            | "hcl"
            | "tf"
            | "proto"
            | "graphql"
            | "gql"
            | "qnt"
            | "lean"
            | "dfy"
            | "ls"
            | "tla"
            | "als"
            | "v"
            | "p"
    ) || (matches!(extension, "json" | "yaml" | "yml" | "toml")
        && matches!(
            stem,
            "config" | "defaults" | "commands" | "permissions" | "routes"
        ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tracks_old_and_new_lines_and_collapses_duplicates() {
        let patch = "+++ b/src/api.py\n@@ -10,4 +20,5 @@ def register():\n unchanged\n-    router.get('/old')\n+    router.post('/new')\n+    router.post('/new')\n     unchanged\n-    return 0\n+    return 1\n";
        assert_eq!(
            signals(patch),
            vec![
                json!({"kind":"route","symbol":"/old","line":11,"side":"base"}),
                json!({"kind":"route","symbol":"/new","line":21,"side":"head"}),
                json!({"kind":"symbol","symbol":"register","line":13,"side":"base"}),
                json!({"kind":"symbol","symbol":"register","line":24,"side":"head"}),
            ]
        );
    }

    #[test]
    fn recognizes_behavior_across_languages() {
        let patch = "@@ -0,0 +1,8 @@\n+func (s Server) Save() {}\n+Button(\"Continue\")\n+cmd.Flags().String(\"format\", \"text\", \"\")\n+#[arg(long, default_value_t = 1)]\n+check_permission(user)\n+validateLength(input)\n+action increment = value' = value + 1\n+export const choose = (item) => item\n";
        let got = signals(patch);
        for (kind, symbol) in [
            ("symbol", "Save"),
            ("ui-action", "Continue"),
            ("cli-option", "format"),
            ("default", "default_value_t"),
            ("permission", "check_permission"),
            ("validation", "validateLength"),
            ("formal-model", "increment"),
            ("symbol", "choose"),
        ] {
            assert!(
                got.iter()
                    .any(|item| item["kind"] == kind && item["symbol"] == symbol),
                "{kind} {symbol}"
            );
        }
    }

    #[test]
    fn filters_tests_generated_sources_and_release_files() {
        for path in [
            "src/main.rs",
            "nomad/jobs/agent.nomad.hcl",
            "ios/Inbox.swift",
            "server/api.go",
            "web/page.tsx",
            "formal/Flow.qnt",
            "formal/proof.lean",
            "src/commands.json",
        ] {
            assert!(relevant(path), "{path}");
        }
        for path in [
            "src/api_test.go",
            "ios/MotiveTests/Inbox.swift",
            "src/checks.test.ts",
            "js/button.generated.ts",
            "fixtures/server.py",
            "docs/Guide.md",
            ".github/workflows/release.yml",
            "package-lock.json",
        ] {
            assert!(!relevant(path), "{path}");
        }
    }
}
