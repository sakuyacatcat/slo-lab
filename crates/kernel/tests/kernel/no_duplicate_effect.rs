mod どの_item_も応答中の_node_の効果が1以下なら成り立つ {
    use slo_kernel::Action::{Dispatch, StoreFail};
    use slo_kernel::{ItemId, no_duplicate_effect};

    use crate::run::{DISPATCH, Nodes, Run, Setup, WEB, effect, start};

    #[test]
    fn 境界値_効果が0から2_なら_2のときだけ偽() {
        let setup = Setup {
            idempotent: false,
            ..WEB
        };
        let steps = [
            DISPATCH,
            DISPATCH,
            start(0, 0),
            start(1, 1),
            effect(0),
            effect(1),
        ];
        let holds =
            [4, 5, 6].map(|taken| no_duplicate_effect(&Run::after(setup, &steps[..taken]).state));
        assert_eq!(holds, [true, true, false]);
    }

    #[test]
    fn 同値分割_2つのitemに効果が1つずつ_なら_真() {
        let setup = Setup {
            idempotent: false,
            ..WEB
        };
        let steps = [
            DISPATCH,
            Dispatch(ItemId(1)),
            start(0, 0),
            start(1, 1),
            effect(0),
            effect(1),
        ];
        assert!(no_duplicate_effect(&Run::after(setup, &steps).state));
    }

    #[test]
    fn 同値分割_二重の効果を持つ_node_が失われた_なら_真() {
        let setup = Setup {
            idempotent: false,
            store_failures: 1,
            nodes: Nodes::Single,
            ..WEB
        };
        let steps = [
            DISPATCH,
            DISPATCH,
            start(0, 0),
            start(1, 1),
            effect(0),
            effect(1),
            StoreFail,
        ];
        assert!(no_duplicate_effect(&Run::after(setup, &steps).state));
    }
}
