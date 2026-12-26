#[cfg(test)]
mod workspace_edges {
    use std::collections::{BTreeMap, BTreeSet};
    use std::process::Command;

    use serde_json::Value;

    type Edges = BTreeMap<String, BTreeSet<String>>;

    /// ADR-0003 の表。crate と、依存してよい workspace 内の crate。
    const ALLOWED: &[(&str, &[&str])] = &[
        ("slo-model", &[]),
        ("slo-template", &["slo-model"]),
        ("slo-kernel", &["slo-model"]),
        ("slo-check", &["slo-model", "slo-kernel"]),
        ("slo-sim", &["slo-model", "slo-kernel"]),
        ("slo-assess", &["slo-model", "slo-check", "slo-sim"]),
        (
            "slo-wasm",
            &[
                "slo-model",
                "slo-template",
                "slo-kernel",
                "slo-check",
                "slo-sim",
                "slo-assess",
            ],
        ),
        ("slo-canary", &[]),
    ];

    fn allowed_edges() -> Edges {
        ALLOWED
            .iter()
            .map(|(name, deps)| {
                let deps = deps.iter().map(ToString::to_string).collect();
                (name.to_string(), deps)
            })
            .collect()
    }

    /// `dev-dependencies` と `build-dependencies` も辺に数える。
    fn workspace_edges() -> Edges {
        let output = Command::new(env!("CARGO"))
            .args(["metadata", "--no-deps", "--format-version=1"])
            .output()
            .expect("cargo metadata starts");
        assert!(
            output.status.success(),
            "cargo metadata failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        let metadata: Value = serde_json::from_slice(&output.stdout).expect("metadata is JSON");
        array(&metadata, "packages")
            .iter()
            .map(|package| {
                let deps = array(package, "dependencies")
                    .iter()
                    .filter(|dependency| dependency.get("path").is_some())
                    .map(name)
                    .collect();
                (name(package), deps)
            })
            .collect()
    }

    fn array<'a>(value: &'a Value, key: &str) -> &'a [Value] {
        value
            .get(key)
            .and_then(Value::as_array)
            .unwrap_or_else(|| panic!("cargo metadata has no array `{key}`"))
    }

    fn name(value: &Value) -> String {
        value
            .get("name")
            .and_then(Value::as_str)
            .expect("cargo metadata has a name")
            .to_owned()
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

    mod 依存の辺は_adr_0003_の表と一致する {
        use super::{allowed_edges, only_in, workspace_edges};

        #[test]
        fn デシジョンテーブル_全crateの組_なら_表にある組だけに辺がある() {
            let actual = workspace_edges();
            let allowed = allowed_edges();
            let unexpected = only_in(&actual, &allowed);
            let missing = only_in(&allowed, &actual);
            assert!(
                unexpected.is_empty() && missing.is_empty(),
                "表にない: {unexpected:?}\n表にあるのに存在しない: {missing:?}"
            );
        }
    }
}
