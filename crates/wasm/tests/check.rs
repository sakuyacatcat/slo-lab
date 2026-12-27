#[cfg(test)]
mod shared;

#[cfg(test)]
mod table {
    use std::fs;
    use std::path::{Path, PathBuf};

    use slo_wasm::dto::{AckOrder, Number, Replication, Spec, StoreNodes};

    use self::Verdict::{Holds, Violated};

    #[derive(Debug, PartialEq)]
    pub enum Verdict {
        Holds,
        /// 反例の手数。
        Violated(usize),
    }

    pub struct Row {
        /// `fixtures/check` の中のディレクトリの名前。
        pub name: &'static str,
        change: fn(&mut Spec),
        /// `NoDuplicateEffect`、`NoLostAckedWork`、`AlwaysCompletable` の順。
        pub verdicts: [Verdict; 3],
    }

    /// `docs/design.md` の「プロトタイプが示したこと」にある判定表の 9 構成。
    pub const TABLE: [Row; 9] = [
        Row {
            name: "no-retry",
            change: |spec| {
                spec.stage.delivery.max_attempts = Number::Integer(1);
                spec.stage.store.idempotent_effect = false;
            },
            verdicts: [Holds, Holds, Violated(3)],
        },
        Row {
            name: "retry-without-idempotency",
            change: |spec| spec.stage.store.idempotent_effect = false,
            verdicts: [Violated(6), Holds, Holds],
        },
        Row {
            name: "retry-with-idempotency",
            change: |_| {},
            verdicts: [Holds, Holds, Holds],
        },
        Row {
            name: "single-replica",
            change: |spec| spec.stage.pool.replicas = Number::Integer(1),
            verdicts: [Holds, Holds, Violated(1)],
        },
        Row {
            name: "single-store-one-failure",
            change: |spec| {
                spec.stage.store.nodes = StoreNodes::Single;
                spec.faults.store_failures = Number::Integer(1);
            },
            verdicts: [Holds, Violated(5), Violated(1)],
        },
        Row {
            name: "async-standby-one-failure",
            change: |spec| {
                spec.stage.store.nodes = StoreNodes::Standby {
                    replication: Replication::Async { lag: 0.5 },
                    failover: 30.0,
                };
                spec.faults.store_failures = Number::Integer(1);
            },
            verdicts: [Holds, Violated(5), Violated(4)],
        },
        Row {
            name: "sync-standby-one-failure",
            change: |spec| spec.faults.store_failures = Number::Integer(1),
            verdicts: [Holds, Holds, Holds],
        },
        Row {
            name: "sync-standby-two-failures",
            change: |spec| spec.faults.store_failures = Number::Integer(2),
            verdicts: [Holds, Violated(7), Violated(3)],
        },
        Row {
            name: "ack-before-effect",
            change: |spec| spec.stage.delivery.ack = AckOrder::BeforeEffect,
            verdicts: [Holds, Violated(4), Violated(4)],
        },
    ];

    impl Row {
        /// 判定表の前提は、処理役 2 台、crash 1 回まで。ほかは既定の Web と同じにする。
        pub fn spec(&self) -> Spec {
            let mut spec = default_web();
            spec.stage.pool.replicas = Number::Integer(2);
            spec.faults.store_failures = Number::Integer(0);
            spec.slos.clear();
            spec.scenarios.clear();
            (self.change)(&mut spec);
            spec
        }
    }

    pub fn default_web() -> Spec {
        let json = fs::read_to_string(fixtures().join("spec/default-web/input.json"));
        serde_json::from_str(&json.expect("fixture is readable")).expect("fixture is a spec")
    }

    pub fn fixtures() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures")
    }
}

#[cfg(test)]
mod check {
    mod 判定表の構成に期待どおりの判定と手数の反例を返す {
        use serde_json::Value;
        use slo_wasm::check;

        use crate::table::{TABLE, Verdict};

        fn verdict(outcome: &Value) -> Verdict {
            match outcome["kind"].as_str() {
                Some("holds") => Verdict::Holds,
                Some("violated") => {
                    Verdict::Violated(outcome["trace"].as_array().expect("trace").len())
                }
                _ => panic!("判定表にない結果: {outcome}"),
            }
        }

        #[test]
        fn デシジョンテーブル_判定表の9構成_なら_性質ごとの判定と反例の手数が表と一致() {
            for row in TABLE {
                let json = serde_json::to_string(&row.spec()).expect("spec is JSON");
                let response: Value =
                    serde_json::from_str(&check(&json)).expect("response is JSON");
                let actual = [
                    "no_duplicate_effect",
                    "no_lost_acked_work",
                    "always_completable",
                ]
                .map(|property| verdict(&response["value"][property]));
                assert_eq!(actual, row.verdicts, "{}", row.name);
            }
        }
    }

    mod 判定表の構成と_fixtures_が一致する {
        use std::{env, fs};

        use slo_wasm::check;

        use crate::table::{TABLE, fixtures};

        /// `output.json` は `check` に作らせた応答で、変化に気づくためにある。要求は判定表のほうである。
        /// `make fixtures-write` は、環境変数 `WRITE_FIXTURES` を付けてこのテストを走らせる。
        #[test]
        fn デシジョンテーブル_判定表の9構成_なら_入力はその_spec_で出力はその応答() {
            for row in TABLE {
                let input = serde_json::to_string_pretty(&row.spec()).expect("spec is JSON");
                let output = check(&input);
                let case = fixtures().join("check").join(row.name);
                for (file, text) in [("input.json", input), ("output.json", output)] {
                    let path = case.join(file);
                    let text = format!("{text}\n");
                    if env::var_os("WRITE_FIXTURES").is_some() {
                        fs::create_dir_all(&case).expect("fixtures is writable");
                        fs::write(&path, &text).expect("fixtures is writable");
                    }
                    let fixture = fs::read_to_string(&path).expect("fixture is readable");
                    assert_eq!(text, fixture, "{} が違う", path.display());
                }
            }
        }
    }

    mod 読めない入力と検証で断る入力には_parse_spec_と同じ誤りを返す {
        use std::fs;

        use slo_wasm::check;

        use crate::table::fixtures;

        #[test]
        fn デシジョンテーブル_fixtures_spec_の誤りの入力_なら_同じ場所の出力とバイト列が一致() {
            for name in [
                "invalid-json",
                "wrong-shape",
                "negative-count",
                "three-errors",
            ] {
                let case = fixtures().join("spec").join(name);
                let read = |file| fs::read_to_string(case.join(file)).expect("fixture is a pair");
                let actual = format!("{}\n", check(&read("input.json")));
                assert_eq!(actual, read("output.json"), "{name}");
            }
        }
    }
}

#[cfg(test)]
mod dto_check_outcomes {
    mod checker_の結果を取り違えずに写す {
        use serde_json::json;
        use slo_check::{CheckOutcome, CheckOutcomes};
        use slo_kernel::{Action, AttemptId, ItemId, ProcId};
        use slo_model::validate;
        use slo_wasm::dto;

        use crate::table::default_web;

        #[test]
        fn デシジョンテーブル_3通りの結果と9種類の手_なら_性質と順番と番号が同じ_json() {
            let mut spec = default_web();
            spec.faults.store_failures = dto::Number::Integer(2);
            let bounds = validate(&spec.into()).expect("規則を満たす").faults();
            let outcomes = dto::CheckOutcomes::from(CheckOutcomes {
                no_duplicate_effect: CheckOutcome::Violated {
                    bounds,
                    trace: vec![
                        Action::Dispatch(ItemId(10)),
                        Action::GiveUp(ItemId(11)),
                        Action::Start(AttemptId(12), ProcId(13)),
                        Action::Effect(AttemptId(14)),
                        Action::Ack(AttemptId(15)),
                        Action::Crash(ProcId(16)),
                        Action::Replicate(ItemId(17)),
                        Action::StoreFail,
                        Action::StoreRecover,
                    ],
                },
                no_lost_acked_work: CheckOutcome::Holds { bounds, states: 20 },
                always_completable: CheckOutcome::LimitReached { bounds, states: 21 },
            });
            let bounds = json!({ "processor_crashes": 1, "store_failures": 2 });
            assert_eq!(
                serde_json::to_value(outcomes).expect("outcomes are JSON"),
                json!({
                    "no_duplicate_effect": {
                        "kind": "violated",
                        "bounds": bounds,
                        "trace": [
                            { "kind": "dispatch", "item": 10 },
                            { "kind": "giveUp", "item": 11 },
                            { "kind": "start", "attempt": 12, "processor": 13 },
                            { "kind": "effect", "attempt": 14 },
                            { "kind": "ack", "attempt": 15 },
                            { "kind": "crash", "processor": 16 },
                            { "kind": "replicate", "item": 17 },
                            { "kind": "storeFail" },
                            { "kind": "storeRecover" },
                        ],
                    },
                    "no_lost_acked_work": { "kind": "holds", "bounds": bounds, "states": 20 },
                    "always_completable": { "kind": "limitReached", "bounds": bounds, "states": 21 },
                })
            );
        }
    }

    mod json_にして戻すと元の値に等しい {
        use proptest::collection::vec;
        use proptest::prelude::*;
        use slo_wasm::dto::{Action, CheckOutcome, CheckOutcomes, FaultBounds, Number};

        use crate::shared::config;

        fn outcomes() -> impl Strategy<Value = CheckOutcomes> {
            (outcome(), outcome(), outcome()).prop_map(
                |(no_duplicate_effect, no_lost_acked_work, always_completable)| CheckOutcomes {
                    no_duplicate_effect,
                    no_lost_acked_work,
                    always_completable,
                },
            )
        }

        fn outcome() -> impl Strategy<Value = CheckOutcome> {
            let bounds = || {
                any::<(u32, u32)>().prop_map(|(processor_crashes, store_failures)| FaultBounds {
                    processor_crashes: Number::Integer(processor_crashes),
                    store_failures: Number::Integer(store_failures),
                })
            };
            prop_oneof![
                (bounds(), any::<u32>())
                    .prop_map(|(bounds, states)| CheckOutcome::Holds { bounds, states }),
                (bounds(), vec(action(), 0..10))
                    .prop_map(|(bounds, trace)| CheckOutcome::Violated { bounds, trace }),
                (bounds(), any::<u32>())
                    .prop_map(|(bounds, states)| CheckOutcome::LimitReached { bounds, states }),
            ]
        }

        fn action() -> impl Strategy<Value = Action> {
            prop_oneof![
                any::<u32>().prop_map(|item| Action::Dispatch { item }),
                any::<u32>().prop_map(|item| Action::GiveUp { item }),
                any::<(u32, u32)>()
                    .prop_map(|(attempt, processor)| Action::Start { attempt, processor }),
                any::<u32>().prop_map(|attempt| Action::Effect { attempt }),
                any::<u32>().prop_map(|attempt| Action::Ack { attempt }),
                any::<u32>().prop_map(|processor| Action::Crash { processor }),
                any::<u32>().prop_map(|item| Action::Replicate { item }),
                Just(Action::StoreFail),
                Just(Action::StoreRecover),
            ]
        }

        proptest! {
            #![proptest_config(config())]

            #[test]
            fn 性質_任意の結果_なら_元の値と等しい(outcomes in outcomes()) {
                let json = serde_json::to_string(&outcomes).expect("outcomes are JSON");
                prop_assert_eq!(serde_json::from_str::<CheckOutcomes>(&json).expect("same shape"), outcomes);
            }
        }
    }
}
