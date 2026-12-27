use std::path::Path;
use std::{env, fs};

use slo_wasm::dto::Spec;

/// `path` は、`check/no-retry/input.json` のように、`fixtures` から数える。
pub fn read(path: &str) -> String {
    fs::read_to_string(root().join(path)).expect("fixture is readable")
}

/// `fixtures/spec` の `name` の入力。
pub fn spec(name: &str) -> Spec {
    serde_json::from_str(&read(&format!("spec/{name}/input.json"))).expect("fixture is a spec")
}

/// `make fixtures-write` は、環境変数 `WRITE_FIXTURES` を付けて、これを呼ぶテストを走らせる。
pub fn assert_fixture(path: &str, text: &str) {
    let text = format!("{text}\n");
    if env::var_os("WRITE_FIXTURES").is_some() {
        let file = root().join(path);
        fs::create_dir_all(file.parent().expect("path has a directory"))
            .expect("fixtures is writable");
        fs::write(file, &text).expect("fixtures is writable");
    }
    assert_eq!(text, read(path), "{path} が違う");
}

fn root() -> &'static Path {
    Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures"))
}
