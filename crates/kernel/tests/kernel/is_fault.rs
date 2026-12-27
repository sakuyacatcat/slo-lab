mod crash_と_store_fail_だけが障害である {
    use slo_kernel::Action::{self, StoreFail, StoreRecover};

    use crate::run::{DISPATCH, GIVE_UP, REPLICATE, ack, crash, effect, start};

    #[test]
    fn デシジョンテーブル_9種の手_なら_crash_と_store_fail_だけが_true() {
        let actions = [
            DISPATCH,
            GIVE_UP,
            start(0, 0),
            effect(0),
            ack(0),
            crash(0),
            REPLICATE,
            StoreFail,
            StoreRecover,
        ];
        let faults: Vec<_> = actions
            .into_iter()
            .filter(|action| Action::is_fault(*action))
            .collect();
        assert_eq!(faults, [crash(0), StoreFail]);
    }
}
