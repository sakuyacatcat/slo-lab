mod 成功した_item_に効果かこれから効果を残す_attempt_があれば成り立つ {
    use slo_kernel::Action::{self, Dispatch, StoreFail};
    use slo_kernel::{ItemId, no_lost_acked_work};

    use crate::run::{Ack, DISPATCH, GIVE_UP, Nodes, Run, Setup, WEB, ack, crash, effect, start};

    const EFFECT_FIRST: Setup = Setup {
        store_failures: 1,
        nodes: Nodes::Single,
        ..WEB
    };
    const ACK_FIRST: Setup = Setup {
        ack: Ack::BeforeEffect,
        ..EFFECT_FIRST
    };

    fn check(table: &[(&str, Setup, &[Action], bool)]) {
        let actual: Vec<_> = table
            .iter()
            .map(|&(when, setup, steps, _)| {
                (when, no_lost_acked_work(&Run::after(setup, steps).state))
            })
            .collect();
        let expected: Vec<_> = table.iter().map(|row| (row.0, row.3)).collect();
        assert_eq!(actual, expected);
    }

    #[test]
    fn デシジョンテーブル_結末と効果の組_なら_成功して効果がないときだけ偽() {
        check(&[
            (
                "未決で、効果がない",
                EFFECT_FIRST,
                &[DISPATCH, start(0, 0)],
                true,
            ),
            (
                "未決で、効果が失われた",
                EFFECT_FIRST,
                &[DISPATCH, start(0, 0), effect(0), StoreFail, crash(0)],
                true,
            ),
            (
                "あきらめて、効果がない",
                EFFECT_FIRST,
                &[DISPATCH, DISPATCH, GIVE_UP],
                true,
            ),
            (
                "成功して、効果がある",
                EFFECT_FIRST,
                &[DISPATCH, start(0, 0), effect(0), ack(0)],
                true,
            ),
            (
                "成功して、効果が失われた",
                EFFECT_FIRST,
                &[DISPATCH, start(0, 0), effect(0), ack(0), StoreFail],
                false,
            ),
        ]);
    }

    #[test]
    fn デシジョンテーブル_成功して効果がないitemのattemptの段階_なら_effect前のattemptがあるときだけ真()
     {
        let lost = [
            DISPATCH,
            DISPATCH,
            start(0, 0),
            effect(0),
            ack(0),
            StoreFail,
        ];
        let lost_while_started = [
            DISPATCH,
            DISPATCH,
            start(0, 0),
            start(1, 1),
            effect(0),
            ack(0),
            StoreFail,
        ];
        let lost_while_effected = [
            DISPATCH,
            DISPATCH,
            start(0, 0),
            start(1, 1),
            effect(0),
            effect(1),
            ack(0),
            StoreFail,
        ];
        check(&[
            ("待っている", EFFECT_FIRST, &lost, true),
            ("処理中", EFFECT_FIRST, &lost_while_started, true),
            ("effect を残した", EFFECT_FIRST, &lost_while_effected, false),
            (
                "ack を返した",
                ACK_FIRST,
                &[DISPATCH, start(0, 0), ack(0)],
                true,
            ),
            (
                "ack を返して消えた",
                ACK_FIRST,
                &[DISPATCH, start(0, 0), ack(0), crash(0)],
                false,
            ),
            (
                "別の Item の attempt だけが生きている",
                ACK_FIRST,
                &[DISPATCH, Dispatch(ItemId(1)), start(0, 0), ack(0), crash(0)],
                false,
            ),
        ]);
    }
}
