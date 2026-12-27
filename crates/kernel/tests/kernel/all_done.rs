mod すべての_item_が成功し効果が残っていれば成り立つ {
    use slo_kernel::Action::{self, StoreFail};
    use slo_kernel::all_done;

    use crate::run::{Ack, DISPATCH, GIVE_UP, ITEM, Nodes, Run, Setup, WEB, ack, effect, start};
    use crate::walk::ITEMS;

    #[test]
    fn デシジョンテーブル_結末と効果の組_なら_成功して効果があるときだけ真() {
        let effect_first = Setup {
            store_failures: 1,
            nodes: Nodes::Single,
            ..WEB
        };
        let ack_first = Setup {
            ack: Ack::BeforeEffect,
            ..WEB
        };
        let table: &[(&str, Setup, &[Action], bool)] = &[
            ("未送信", effect_first, &[], false),
            (
                "未決で、効果がある",
                effect_first,
                &[DISPATCH, start(0, 0), effect(0)],
                false,
            ),
            (
                "成功して、効果がまだない",
                ack_first,
                &[DISPATCH, start(0, 0), ack(0)],
                false,
            ),
            (
                "成功して、効果がある",
                effect_first,
                &[DISPATCH, start(0, 0), effect(0), ack(0)],
                true,
            ),
            (
                "成功して、効果が失われた",
                effect_first,
                &[DISPATCH, start(0, 0), effect(0), ack(0), StoreFail],
                false,
            ),
            (
                "あきらめて、効果がある",
                effect_first,
                &[DISPATCH, DISPATCH, start(0, 0), GIVE_UP, effect(0)],
                false,
            ),
        ];
        for &(when, setup, steps, expected) in table {
            assert_eq!(
                all_done(&Run::after(setup, steps).state, &[ITEM]),
                expected,
                "{when}"
            );
        }
    }

    #[test]
    fn 同値分割_2つのitemの片方だけが終わった_なら_偽() {
        let run = Run::after(WEB, &[DISPATCH, start(0, 0), effect(0), ack(0)]);
        assert!(!all_done(&run.state, &ITEMS));
    }
}
