use slo_kernel::{Action, Timing};

use crate::run::{Run, Setup};

/// 状態の説明、構成、そこまでの手、試す手、`Spurious` と `Timely` で通るか。
type Row<'a> = (&'a str, Setup, &'a [Action], Action, [bool; 2]);

fn check(table: &[Row]) {
    let actual: Vec<_> = table
        .iter()
        .map(|&(when, setup, steps, action, _)| {
            let run = Run::after(setup, steps);
            (
                when,
                [Timing::Spurious, Timing::Timely].map(|timing| run.allows(action, timing)),
            )
        })
        .collect();
    let expected: Vec<_> = table.iter().map(|row| (row.0, row.4)).collect();
    assert_eq!(actual, expected);
}

const YES: [bool; 2] = [true, true];
const NO: [bool; 2] = [false, false];
/// attempt が生きているので、`Timely` では通らない。
const SPURIOUS_ONLY: [bool; 2] = [true, false];

mod dispatch_は結末が未決で回数が残る_item_にだけ通る {
    use slo_kernel::{Action, ItemId};

    use super::{NO, SPURIOUS_ONLY, YES, check};
    use crate::run::{DISPATCH, GIVE_UP, Setup, WEB, ack, crash, effect, start};

    const OTHER: Action = Action::Dispatch(ItemId(1));

    #[test]
    fn デシジョンテーブル_結末と残りの回数と生きたattemptの組_なら_timely_では生きたattemptがないときだけ通る()
     {
        let two_crashes = Setup { crashes: 2, ..WEB };
        let no_retry = Setup {
            max_attempts: 1,
            ..WEB
        };
        check(&[
            ("未送信", WEB, &[], DISPATCH, YES),
            (
                "待っている attempt がある",
                WEB,
                &[DISPATCH],
                DISPATCH,
                SPURIOUS_ONLY,
            ),
            (
                "処理中の attempt がある",
                WEB,
                &[DISPATCH, start(0, 0)],
                DISPATCH,
                SPURIOUS_ONLY,
            ),
            (
                "attempt が消えた",
                WEB,
                &[DISPATCH, start(0, 0), crash(0)],
                DISPATCH,
                YES,
            ),
            (
                "回数を使い切り、attempt が生きている",
                WEB,
                &[DISPATCH, DISPATCH],
                DISPATCH,
                NO,
            ),
            (
                "回数を使い切り、attempt が消えた",
                two_crashes,
                &[
                    DISPATCH,
                    DISPATCH,
                    start(0, 0),
                    start(1, 1),
                    crash(0),
                    crash(1),
                ],
                DISPATCH,
                NO,
            ),
            (
                "retry なしで 1 回届けた",
                no_retry,
                &[DISPATCH],
                DISPATCH,
                NO,
            ),
            (
                "成功した",
                WEB,
                &[DISPATCH, start(0, 0), effect(0), ack(0)],
                DISPATCH,
                NO,
            ),
            (
                "あきらめた",
                WEB,
                &[DISPATCH, DISPATCH, GIVE_UP],
                DISPATCH,
                NO,
            ),
            (
                "ほかの Item の attempt だけが生きている",
                WEB,
                &[DISPATCH],
                OTHER,
                YES,
            ),
        ]);
    }
}

mod give_up_は結末が未決で回数を使い切った_item_にだけ通る {
    use slo_kernel::{Action, ItemId};

    use super::{NO, SPURIOUS_ONLY, YES, check};
    use crate::run::{DISPATCH, GIVE_UP, Setup, WEB, ack, crash, effect, start};

    #[test]
    fn デシジョンテーブル_結末と残りの回数と生きたattemptの組_なら_timely_では生きたattemptがないときだけ通る()
     {
        let two_crashes = Setup { crashes: 2, ..WEB };
        let no_retry = Setup {
            max_attempts: 1,
            ..WEB
        };
        let lost = [DISPATCH, start(0, 0), crash(0)];
        check(&[
            ("未送信", WEB, &[], GIVE_UP, NO),
            (
                "回数が残り、attempt が生きている",
                WEB,
                &[DISPATCH],
                GIVE_UP,
                NO,
            ),
            ("回数が残り、attempt が消えた", WEB, &lost, GIVE_UP, NO),
            (
                "回数を使い切り、attempt が生きている",
                WEB,
                &[DISPATCH, DISPATCH],
                GIVE_UP,
                SPURIOUS_ONLY,
            ),
            (
                "回数を使い切り、attempt が 1 つだけ消えた",
                WEB,
                &[DISPATCH, DISPATCH, start(0, 0), crash(0)],
                GIVE_UP,
                SPURIOUS_ONLY,
            ),
            (
                "回数を使い切り、attempt がすべて消えた",
                two_crashes,
                &[
                    DISPATCH,
                    DISPATCH,
                    start(0, 0),
                    start(1, 1),
                    crash(0),
                    crash(1),
                ],
                GIVE_UP,
                YES,
            ),
            (
                "retry なしで attempt が消えた",
                no_retry,
                &lost,
                GIVE_UP,
                YES,
            ),
            (
                "ほかの Item の attempt だけが生きている",
                no_retry,
                &[DISPATCH, start(0, 0), crash(0), Action::Dispatch(ItemId(1))],
                GIVE_UP,
                YES,
            ),
            (
                "回数を使い切って成功した",
                no_retry,
                &[DISPATCH, start(0, 0), effect(0), ack(0)],
                GIVE_UP,
                NO,
            ),
            (
                "もうあきらめた",
                WEB,
                &[DISPATCH, DISPATCH, GIVE_UP],
                GIVE_UP,
                NO,
            ),
        ]);
    }
}

mod start_は待っている_attempt_と動いている処理役の組にだけ通る {
    use super::{NO, YES, check};
    use crate::run::{Ack, DISPATCH, Setup, WEB, ack, crash, effect, start};

    #[test]
    fn デシジョンテーブル_attemptの段階と処理役の生死の組_なら_待っていて動いているときだけ通る() {
        let ack_first = Setup {
            ack: Ack::BeforeEffect,
            ..WEB
        };
        check(&[
            ("最初の処理役", WEB, &[DISPATCH], start(0, 0), YES),
            ("最後の処理役", WEB, &[DISPATCH], start(0, 2), YES),
            ("いない処理役", WEB, &[DISPATCH], start(0, 3), NO),
            (
                "止まった処理役",
                WEB,
                &[DISPATCH, crash(0)],
                start(0, 0),
                NO,
            ),
            (
                "止まっていない処理役",
                WEB,
                &[DISPATCH, crash(0)],
                start(0, 1),
                YES,
            ),
            (
                "まだ届けていない attempt",
                WEB,
                &[DISPATCH],
                start(1, 0),
                NO,
            ),
            (
                "処理中の attempt",
                WEB,
                &[DISPATCH, start(0, 0)],
                start(0, 1),
                NO,
            ),
            (
                "effect を残した attempt",
                WEB,
                &[DISPATCH, start(0, 0), effect(0)],
                start(0, 1),
                NO,
            ),
            (
                "ack を返した attempt",
                ack_first,
                &[DISPATCH, start(0, 0), ack(0)],
                start(0, 1),
                NO,
            ),
            (
                "消えた attempt",
                WEB,
                &[DISPATCH, start(0, 0), crash(0)],
                start(0, 1),
                NO,
            ),
            (
                "ほかの attempt を持つ処理役",
                WEB,
                &[DISPATCH, DISPATCH, start(0, 0)],
                start(1, 0),
                YES,
            ),
        ]);
    }
}

mod effect_は順番が来た_attempt_に_store_が応答できるときだけ通る {
    use slo_kernel::Action::{StoreFail, StoreRecover};

    use super::{NO, YES, check};
    use crate::run::{Ack, DISPATCH, Nodes, Setup, WEB, ack, crash, effect, start};

    #[test]
    fn デシジョンテーブル_attemptの段階とackの順番の組_なら_effectの番のときだけ通る() {
        let ack_first = Setup {
            ack: Ack::BeforeEffect,
            ..WEB
        };
        let started = [DISPATCH, start(0, 0)];
        check(&[
            ("effect が先で、待っている", WEB, &[DISPATCH], effect(0), NO),
            ("effect が先で、処理中", WEB, &started, effect(0), YES),
            (
                "effect が先で、effect を残した",
                WEB,
                &[DISPATCH, start(0, 0), effect(0)],
                effect(0),
                NO,
            ),
            (
                "ack が先で、待っている",
                ack_first,
                &[DISPATCH],
                effect(0),
                NO,
            ),
            ("ack が先で、処理中", ack_first, &started, effect(0), NO),
            (
                "ack が先で、ack を返した",
                ack_first,
                &[DISPATCH, start(0, 0), ack(0)],
                effect(0),
                YES,
            ),
            ("まだ届けていない attempt", WEB, &started, effect(1), NO),
            (
                "消えた attempt",
                WEB,
                &[DISPATCH, start(0, 0), crash(0)],
                effect(0),
                NO,
            ),
        ]);
    }

    #[test]
    fn デシジョンテーブル_処理中のattemptとstoreの状態の組_なら_応答できるときだけ通る() {
        let sync = Setup {
            store_failures: 2,
            ..WEB
        };
        let asynchronous = Setup {
            nodes: Nodes::Async,
            ..sync
        };
        let single = Setup {
            nodes: Nodes::Single,
            ..sync
        };
        let started = [DISPATCH, start(0, 0)];
        let failed = [DISPATCH, start(0, 0), StoreFail];
        let recovered = [DISPATCH, start(0, 0), StoreFail, StoreRecover];
        check(&[
            ("同期複製で 2 台", sync, &started, effect(0), YES),
            ("非同期複製で 2 台", asynchronous, &started, effect(0), YES),
            ("複製なしで 1 台", single, &started, effect(0), YES),
            ("引き継ぎの途中", sync, &failed, effect(0), NO),
            ("引き継いだ", sync, &recovered, effect(0), YES),
            ("複製なしで失われた", single, &failed, effect(0), NO),
        ]);
    }
}

mod ack_は順番が来た_attempt_にだけ通る {
    use slo_kernel::Action::StoreFail;

    use super::{NO, YES, check};
    use crate::run::{Ack, DISPATCH, Setup, WEB, ack, crash, effect, start};

    #[test]
    fn デシジョンテーブル_attemptの段階とackの順番の組_なら_ackの番のときだけ通る() {
        let ack_first = Setup {
            ack: Ack::BeforeEffect,
            ..WEB
        };
        let store_failure = Setup {
            store_failures: 1,
            ..WEB
        };
        let started = [DISPATCH, start(0, 0)];
        let effected = [DISPATCH, start(0, 0), effect(0)];
        check(&[
            ("effect が先で、待っている", WEB, &[DISPATCH], ack(0), NO),
            ("effect が先で、処理中", WEB, &started, ack(0), NO),
            (
                "effect が先で、effect を残した",
                WEB,
                &effected,
                ack(0),
                YES,
            ),
            ("ack が先で、待っている", ack_first, &[DISPATCH], ack(0), NO),
            ("ack が先で、処理中", ack_first, &started, ack(0), YES),
            (
                "ack が先で、ack を返した",
                ack_first,
                &[DISPATCH, start(0, 0), ack(0)],
                ack(0),
                NO,
            ),
            ("まだ届けていない attempt", WEB, &effected, ack(1), NO),
            (
                "消えた attempt",
                WEB,
                &[DISPATCH, start(0, 0), effect(0), crash(0)],
                ack(0),
                NO,
            ),
            (
                "effect を残したあと Store が応答しない",
                store_failure,
                &[DISPATCH, start(0, 0), effect(0), StoreFail],
                ack(0),
                YES,
            ),
        ]);
    }
}

mod crash_は回数の上限まで動いている処理役にだけ通る {
    use super::{NO, YES, check};
    use crate::run::{Setup, WEB, crash};

    #[test]
    fn デシジョンテーブル_残りの回数と処理役の生死の組_なら_残りがあり動いているときだけ通る() {
        let no_crash = Setup { crashes: 0, ..WEB };
        let two_crashes = Setup { crashes: 2, ..WEB };
        check(&[
            ("上限が 0", no_crash, &[], crash(0), NO),
            ("残りがあり、最初の処理役", WEB, &[], crash(0), YES),
            ("残りがあり、最後の処理役", WEB, &[], crash(2), YES),
            ("残りがあり、いない処理役", WEB, &[], crash(3), NO),
            (
                "残りがあり、止まった処理役",
                two_crashes,
                &[crash(0)],
                crash(0),
                NO,
            ),
            (
                "残りがあり、別の処理役",
                two_crashes,
                &[crash(0)],
                crash(1),
                YES,
            ),
            (
                "使い切り、動いている処理役",
                two_crashes,
                &[crash(0), crash(1)],
                crash(2),
                NO,
            ),
        ]);
    }
}

mod replicate_は非同期の複製が遅れているときだけ通る {
    use slo_kernel::Action::{StoreFail, StoreRecover};

    use super::{NO, YES, check};
    use crate::run::{DISPATCH, Nodes, REPLICATE, Setup, WEB, effect, start};

    #[test]
    fn デシジョンテーブル_複製の種類と遅れの組_なら_非同期で遅れているときだけ通る() {
        let sync = Setup {
            store_failures: 1,
            idempotent: false,
            ..WEB
        };
        let asynchronous = Setup {
            nodes: Nodes::Async,
            ..sync
        };
        let single = Setup {
            nodes: Nodes::Single,
            ..sync
        };
        let effected = [DISPATCH, start(0, 0), effect(0)];
        check(&[
            (
                "非同期で、effect がない",
                asynchronous,
                &[DISPATCH, start(0, 0)],
                REPLICATE,
                NO,
            ),
            (
                "非同期で、遅れている",
                asynchronous,
                &effected,
                REPLICATE,
                YES,
            ),
            (
                "非同期で、追いついた",
                asynchronous,
                &[DISPATCH, start(0, 0), effect(0), REPLICATE],
                REPLICATE,
                NO,
            ),
            (
                "非同期で、追いついたあとに effect が増えた",
                asynchronous,
                &[
                    DISPATCH,
                    DISPATCH,
                    start(0, 0),
                    effect(0),
                    REPLICATE,
                    start(1, 0),
                    effect(1),
                ],
                REPLICATE,
                YES,
            ),
            (
                "非同期で、複製が引き継いだ",
                asynchronous,
                &[DISPATCH, start(0, 0), StoreFail, StoreRecover, effect(0)],
                REPLICATE,
                NO,
            ),
            ("同期で、effect がある", sync, &effected, REPLICATE, NO),
            (
                "複製なしで、effect がある",
                single,
                &effected,
                REPLICATE,
                NO,
            ),
        ]);
    }
}

mod store_fail_は回数の上限まで応答できる_store_にだけ通る {
    use slo_kernel::Action::{StoreFail, StoreRecover};

    use super::{NO, YES, check};
    use crate::run::{Nodes, Setup, WEB};

    #[test]
    fn デシジョンテーブル_残りの回数とstoreの状態の組_なら_残りがあり応答できるときだけ通る() {
        let one = Setup {
            store_failures: 1,
            ..WEB
        };
        let three = Setup {
            store_failures: 3,
            ..WEB
        };
        let asynchronous = Setup {
            nodes: Nodes::Async,
            ..one
        };
        let single = Setup {
            nodes: Nodes::Single,
            ..three
        };
        check(&[
            ("上限が 0", WEB, &[], StoreFail, NO),
            ("同期複製で 2 台", one, &[], StoreFail, YES),
            ("非同期複製で 2 台", asynchronous, &[], StoreFail, YES),
            ("複製なしで 1 台", single, &[], StoreFail, YES),
            (
                "残りがあり、引き継ぎの途中",
                three,
                &[StoreFail],
                StoreFail,
                NO,
            ),
            (
                "残りがあり、引き継いだ",
                three,
                &[StoreFail, StoreRecover],
                StoreFail,
                YES,
            ),
            (
                "使い切り、引き継いだ",
                one,
                &[StoreFail, StoreRecover],
                StoreFail,
                NO,
            ),
            (
                "残りがあり、すべて失われた",
                single,
                &[StoreFail],
                StoreFail,
                NO,
            ),
        ]);
    }
}

mod store_recover_は残った_node_が引き継ぐ途中だけ通る {
    use slo_kernel::Action::{StoreFail, StoreRecover};

    use super::{NO, YES, check};
    use crate::run::{Nodes, Setup, WEB};

    #[test]
    fn デシジョンテーブル_storeの状態_なら_引き継ぎの途中だけ通る() {
        let sync = Setup {
            store_failures: 2,
            ..WEB
        };
        let asynchronous = Setup {
            nodes: Nodes::Async,
            ..sync
        };
        let single = Setup {
            nodes: Nodes::Single,
            ..sync
        };
        check(&[
            ("2 台とも応答できる", sync, &[], StoreRecover, NO),
            (
                "同期複製の引き継ぎの途中",
                sync,
                &[StoreFail],
                StoreRecover,
                YES,
            ),
            (
                "非同期複製の引き継ぎの途中",
                asynchronous,
                &[StoreFail],
                StoreRecover,
                YES,
            ),
            (
                "引き継いだ",
                sync,
                &[StoreFail, StoreRecover],
                StoreRecover,
                NO,
            ),
            ("複製なしで失われた", single, &[StoreFail], StoreRecover, NO),
            (
                "2 台とも失われた",
                sync,
                &[StoreFail, StoreRecover, StoreFail],
                StoreRecover,
                NO,
            ),
        ]);
    }
}
