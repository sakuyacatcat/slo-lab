#[cfg(test)]
mod cargo_metadata {
    use std::process::Command;

    use serde_json::Value;

    pub fn cargo_metadata() -> Value {
        let output = Command::new(env!("CARGO"))
            .args(["metadata", "--no-deps", "--format-version=1"])
            .output()
            .expect("cargo metadata starts");
        assert!(
            output.status.success(),
            "cargo metadata failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        serde_json::from_slice(&output.stdout).expect("metadata is JSON")
    }

    pub fn array<'a>(value: &'a Value, key: &str) -> &'a [Value] {
        value
            .get(key)
            .and_then(Value::as_array)
            .unwrap_or_else(|| panic!("cargo metadata has no array `{key}`"))
    }

    pub fn string<'a>(value: &'a Value, key: &str) -> &'a str {
        value
            .get(key)
            .and_then(Value::as_str)
            .unwrap_or_else(|| panic!("cargo metadata has no string `{key}`"))
    }
}

#[cfg(test)]
mod workspace_edges {
    use std::collections::{BTreeMap, BTreeSet};

    use serde_json::Value;

    use crate::cargo_metadata::{array, cargo_metadata, string};

    type Edges = BTreeMap<String, BTreeSet<String>>;

    struct Row {
        name: &'static str,
        internal: &'static [&'static str],
        external: &'static [&'static str],
        external_in_tests: &'static [&'static str],
    }

    /// ADR-0003 の表。crate と、依存してよい workspace 内の crate と外部の crate。
    /// 最後の列は、`dev-dependencies` にだけ書いてよい外部の crate (ADR-0023)。
    const ALLOWED: &[Row] = &[
        Row {
            name: "slo-model",
            internal: &[],
            external: &[],
            external_in_tests: &["proptest"],
        },
        Row {
            name: "slo-template",
            internal: &["slo-model"],
            external: &[],
            external_in_tests: &["proptest"],
        },
        Row {
            name: "slo-kernel",
            internal: &["slo-model"],
            external: &[],
            external_in_tests: &["proptest"],
        },
        Row {
            name: "slo-check",
            internal: &["slo-model", "slo-kernel"],
            external: &[],
            external_in_tests: &["proptest"],
        },
        Row {
            name: "slo-sim",
            internal: &["slo-model", "slo-kernel"],
            external: &["libm"],
            external_in_tests: &["proptest"],
        },
        Row {
            name: "slo-assess",
            internal: &["slo-model", "slo-check", "slo-sim"],
            // 待ち行列の式の指数関数 (ADR-0052)。
            external: &["libm"],
            external_in_tests: &["proptest"],
        },
        Row {
            name: "slo-wasm",
            internal: &[
                "slo-model",
                "slo-template",
                "slo-kernel",
                "slo-check",
                "slo-sim",
                "slo-assess",
            ],
            external: &["serde", "serde_json", "wasm-bindgen", "ts-rs"],
            external_in_tests: &["proptest"],
        },
        Row {
            name: "slo-canary",
            internal: &[],
            external: &[],
            external_in_tests: &[],
        },
    ];

    fn allowed_edges(columns: fn(&Row) -> Vec<&'static str>) -> Edges {
        ALLOWED
            .iter()
            .map(|row| {
                let deps = columns(row).iter().map(ToString::to_string).collect();
                (row.name.to_owned(), deps)
            })
            .collect()
    }

    /// `dev-dependencies` と `build-dependencies` も辺に数える。
    fn workspace_edges(counts: fn(&Value) -> bool) -> Edges {
        array(&cargo_metadata(), "packages")
            .iter()
            .map(|package| {
                let deps = array(package, "dependencies")
                    .iter()
                    .filter(|dependency| counts(dependency))
                    .map(|dependency| string(dependency, "name").to_owned())
                    .collect();
                (string(package, "name").to_owned(), deps)
            })
            .collect()
    }

    fn is_internal(dependency: &Value) -> bool {
        dependency.get("path").is_some()
    }

    fn is_dev(dependency: &Value) -> bool {
        dependency.get("kind").and_then(Value::as_str) == Some("dev")
    }

    /// `left` にあって `right` にない crate と辺。
    fn only_in(left: &Edges, right: &Edges) -> Vec<String> {
        let mut found = Vec::new();
        for (from, deps) in left {
            let other = right.get(from);
            if other.is_none() {
                found.push(from.clone());
            }
            for to in deps {
                if !other.is_some_and(|other| other.contains(to)) {
                    found.push(format!("{from} -> {to}"));
                }
            }
        }
        found
    }

    mod workspace_内の依存は_adr_0003_の表にあるものだけである {
        use super::{allowed_edges, is_internal, only_in, workspace_edges};

        #[test]
        fn デシジョンテーブル_全crateの組_なら_表にない組に辺がない() {
            let actual = workspace_edges(is_internal);
            let unexpected = only_in(&actual, &allowed_edges(|row| row.internal.to_vec()));
            assert!(unexpected.is_empty(), "表にない: {unexpected:?}");
        }
    }

    mod 外部の_crate_への依存は_adr_0003_の表にあるものだけである {
        use super::{allowed_edges, is_dev, is_internal, only_in, workspace_edges};

        #[test]
        fn デシジョンテーブル_全crateと外部のcrateの組_なら_表にない組に辺がない() {
            let actual =
                workspace_edges(|dependency| !is_internal(dependency) && !is_dev(dependency));
            let unexpected = only_in(&actual, &allowed_edges(|row| row.external.to_vec()));
            assert!(
                unexpected.is_empty(),
                "表にない外部の crate: {unexpected:?}"
            );
        }

        #[test]
        fn デシジョンテーブル_全crateとテスト用の外部のcrateの組_なら_表にない組に辺がない() {
            let actual =
                workspace_edges(|dependency| !is_internal(dependency) && is_dev(dependency));
            let allowed = allowed_edges(|row| [row.external, row.external_in_tests].concat());
            let unexpected = only_in(&actual, &allowed);
            assert!(
                unexpected.is_empty(),
                "表にないテスト用の外部の crate: {unexpected:?}"
            );
        }
    }
}

#[cfg(test)]
mod inherits_workspace_lints {
    /// `cargo metadata` は `[lints]` を出さないので、manifest の文字列を調べる。
    fn inherits_workspace_lints(manifest: &str) -> bool {
        manifest.contains("\n[lints]\nworkspace = true\n")
    }

    mod すべての_member_は_workspace_の_lint_を継承する {
        use std::fs;

        use super::inherits_workspace_lints;
        use crate::cargo_metadata::{array, cargo_metadata, string};

        #[test]
        fn 同値分割_全memberのmanifest_なら_lintsのworkspaceがtrue() {
            let metadata = cargo_metadata();
            let missing: Vec<_> = array(&metadata, "packages")
                .iter()
                .filter(|package| {
                    let manifest = fs::read_to_string(string(package, "manifest_path"));
                    !inherits_workspace_lints(&manifest.expect("manifest is readable"))
                })
                .map(|package| string(package, "name"))
                .collect();
            assert!(
                missing.is_empty(),
                "Cargo.toml に `[lints]` と `workspace = true` の 2 行がない: {missing:?}"
            );
        }
    }
}

#[cfg(test)]
mod clippy_configs {
    use std::collections::BTreeSet;
    use std::path::{Path, PathBuf};

    use crate::cargo_metadata::{array, cargo_metadata, string};

    /// clippy は crate のディレクトリから親へ順に探し、最初に見つけた設定だけを読む。
    fn clippy_configs(root: &Path) -> BTreeSet<PathBuf> {
        array(&cargo_metadata(), "packages")
            .iter()
            .flat_map(|package| {
                Path::new(string(package, "manifest_path"))
                    .ancestors()
                    .skip(1)
                    .take_while(|dir| Some(*dir) != root.parent())
                    .flat_map(|dir| [dir.join("clippy.toml"), dir.join(".clippy.toml")])
                    .collect::<Vec<_>>()
            })
            .filter(|path| path.exists())
            .collect()
    }

    mod clippy_の設定は_workspace_の_root_にだけある {
        use std::path::Path;

        use super::clippy_configs;
        use crate::cargo_metadata::{cargo_metadata, string};

        #[test]
        fn 同値分割_全memberからrootまでのディレクトリ_なら_rootのclippy_tomlだけがある() {
            let metadata = cargo_metadata();
            let root = Path::new(string(&metadata, "workspace_root"));
            let mut stray = clippy_configs(root);
            stray.remove(&root.join("clippy.toml"));
            assert!(
                stray.is_empty(),
                "root の clippy.toml を隠す設定: {stray:?}"
            );
        }
    }
}

#[cfg(test)]
mod wide_integers {
    use std::fs;
    use std::path::Path;

    const WIDE: [&str; 6] = ["u64", "i64", "u128", "i128", "usize", "isize"];

    /// 32 ビットより広い整数の名前がある行。`NonZeroUsize` のように、名前の一部でも数える。
    fn wide_integers(source: &str) -> Vec<&str> {
        source
            .lines()
            .filter(|line| {
                let line = line.to_lowercase();
                WIDE.iter().any(|wide| line.contains(wide))
            })
            .map(str::trim)
            .collect()
    }

    fn sources(dir: &Path) -> Vec<(String, String)> {
        fs::read_dir(dir)
            .expect("source directory is readable")
            .map(|entry| entry.expect("source is readable").path())
            .flat_map(|path| {
                if path.is_dir() {
                    sources(&path)
                } else {
                    let source = fs::read_to_string(&path).expect("source is readable");
                    vec![(path.display().to_string(), source)]
                }
            })
            .collect()
    }

    /// `ts-rs` は `usize` を `number` と書くので、生成した型を見ても分からない (ADR-0022)。
    mod 境界の型を置く_crate_に_32_ビットより広い整数がない {
        use std::path::Path;

        use super::{sources, wide_integers};

        #[test]
        fn デシジョンテーブル_整数の型_なら_32_ビットより広い型の行だけを返す() {
            for (line, wide) in [
                ("pub count: u32,", false),
                ("pub count: i32,", false),
                ("pub count: u64,", true),
                ("pub count: i64,", true),
                ("pub count: u128,", true),
                ("pub count: i128,", true),
                ("pub count: usize,", true),
                ("pub count: isize,", true),
                ("pub count: Option<NonZeroUsize>,", true),
                (r#"#[ts(type = "number")] pub count: u64,"#, true),
            ] {
                assert_eq!(!wide_integers(line).is_empty(), wide, "{line}");
            }
        }

        #[test]
        fn 同値分割_slo_wasm_の全ソース_なら_1行もない() {
            let sources = sources(&Path::new(env!("CARGO_MANIFEST_DIR")).join("src"));
            assert!(!sources.is_empty(), "src is empty");
            let found: Vec<_> = sources
                .iter()
                .flat_map(|(path, source)| {
                    wide_integers(source)
                        .into_iter()
                        .map(move |line| format!("{path}: {line}"))
                })
                .collect();
            assert!(found.is_empty(), "境界の整数は u32 までにする: {found:#?}");
        }
    }
}
