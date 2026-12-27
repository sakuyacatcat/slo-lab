mod 成功したのに効果もこれから効果を残す_attempt_もない_item_だけを返す {
    use slo_kernel::Action::{self, Dispatch, StoreFail};
    use slo_kernel::{ItemId, lost_acked_work};

    use crate::run::{Ack, DISPATCH, ITEM, Nodes, Run, Setup, WEB, ack, crash, effect, start};

    const OTHER: ItemId = ItemId(1);

    fn lost(setup: Setup, steps: &[Action]) -> Vec<ItemId> {
        lost_acked_work(&Run::after(setup, steps).state).collect()
    }

    /// ack が先の構成で、2 つの Item を別の処理役に渡す。
    #[test]
    fn 状態遷移_2つのitemの処理役が順に止まる_なら_止まった処理役のitemが順に加わる() {
        let setup = Setup {
            ack: Ack::BeforeEffect,
            crashes: 2,
            ..WEB
        };
        let steps = [
            DISPATCH,
            Dispatch(OTHER),
            start(0, 0),
            start(1, 1),
            ack(0),
            ack(1),
            crash(1),
            crash(0),
        ];
        let found = [6, 7, 8].map(|taken| lost(setup, &steps[..taken]));
        assert_eq!(found, [vec![], vec![OTHER], vec![ITEM, OTHER]]);
    }

    /// Store が失われると、成功した Item だけを数える。まだ ack していない Item は数えない。
    #[test]
    fn 同値分割_成功したitemと未決のitemの効果が失われる_なら_成功したほうだけ() {
        let setup = Setup {
            store_failures: 1,
            nodes: Nodes::Single,
            ..WEB
        };
        let steps = [
            DISPATCH,
            Dispatch(OTHER),
            start(0, 0),
            start(1, 1),
            effect(0),
            effect(1),
            ack(0),
            StoreFail,
        ];
        assert_eq!(lost(setup, &steps), [ITEM]);
    }
}
