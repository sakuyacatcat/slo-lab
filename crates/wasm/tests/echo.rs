#[cfg(test)]
mod echo {
    mod 要求を_parse_して同じ内容を_result_の形で返す {
        use std::fs;
        use std::path::Path;

        use slo_wasm::echo;

        #[test]
        fn デシジョンテーブル_fixtures_echo_の全入力_なら_期待する出力とバイト列が一致() {
            let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/echo");
            let cases = fs::read_dir(root).expect("fixtures/echo is readable");
            let mut count = 0;
            for case in cases {
                let case = case.expect("fixture is readable").path();
                let read = |name| fs::read_to_string(case.join(name)).expect("fixture is a pair");
                let actual = format!("{}\n", echo(&read("input.json")));
                assert_eq!(actual, read("output.json"), "{}", case.display());
                count += 1;
            }
            assert!(count > 0, "fixtures/echo is empty");
        }
    }
}
