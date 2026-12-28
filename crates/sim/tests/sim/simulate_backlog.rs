use slo_model::unvalidated as raw;

/// 既定の batch。1,000 records ごとの checkpoint で 1,000 Item、Worker 3 台、期限は 06:00。
fn batch() -> raw::Spec {
    let mut spec = crate::setup::backlog(1_000);
    spec.workload = raw::Workload::Backlog {
        items: 1_000.0,
        start: 1_800.0,
    };
    spec.stage.delivery = raw::Delivery {
        max_attempts: 5.0,
        redelivery: raw::Redelivery::Visibility { timeout: 120.0 },
        ack: raw::AckOrder::AfterEffect { effect_at: 0.0 },
    };
    spec.stage.pool = raw::Pool {
        replicas: 3.0,
        concurrency: 1.0,
        service: raw::ServiceTime::Fixed(1_000.0 / 30.0),
    };
    spec.stage.store.idempotent_effect = true;
    spec
}

/// checkpoint なし。Worker 1 台の担当分が 1 つの Item になる。
fn batch_without_checkpoint() -> raw::Spec {
    let service = 1_000_000.0 / 3.0 / 30.0;
    let mut spec = batch();
    spec.workload = raw::Workload::Backlog {
        items: 3.0,
        start: 1_800.0,
    };
    spec.stage.pool.service = raw::ServiceTime::Fixed(service);
    spec.stage.delivery.redelivery = raw::Redelivery::Visibility {
        timeout: 1.1 * service,
    };
    spec
}

mod 構想メモと設計の_batch_の表を再現する {
    use slo_model::unvalidated as raw;
    use slo_sim::Completion;

    use super::{batch, batch_without_checkpoint};
    use crate::setup::{CRASH, at, run_backlog, sweep};

    /// 秒の期待値は、使い捨てプロトタイプの `model_shape.py` の `crash_sweep` の出力。
    /// プロトタイプは計画の P14 で消した。git の履歴 (commit `14a7900` まで) にある。
    fn assert_completes_at(completion: Completion, expected: f64) {
        assert!(
            matches!(completion, Completion::At(at) if (at.get() - expected).abs() < 1e-6),
            "{completion:?} {expected}"
        );
    }

    #[test]
    fn 同値分割_障害なし_なら_checkpointがあってもなくても3時間35分() {
        let (_, with) = run_backlog(&batch(), &[]);
        assert_completes_at(with, 12_933.333_333_333_39);
        let (_, without) = run_backlog(&batch_without_checkpoint(), &[]);
        assert_completes_at(without, 12_911.111_111_111_11);
    }

    /// checkpoint があると、始めの停止がいちばん遅くなる。残りの全量を、2 台で処理するからである。
    /// 1,000 件を 2 台で処理すると、500 回 × 33.33 秒で 16,667 秒。00:30 に足して 05:07:47 (ADR-0054)。
    #[test]
    fn 同値分割_checkpointありで8つの時刻の停止_なら_最悪5時間07分で重複も欠損もない() {
        let (counts, completion) = run_backlog(&batch(), &[sweep(CRASH, 8)]);
        assert_completes_at(completion, 18_466.666_666_666_71);
        assert_eq!((counts.duplicates, counts.lost), (0, 0));
        assert_eq!((counts.succeeded, counts.live_timeouts), (1_000, 0));
    }

    #[test]
    fn 同値分割_checkpointなしで8つの時刻の停止_なら_最悪6時間58分で期限を過ぎる() {
        let (counts, completion) = run_backlog(&batch_without_checkpoint(), &[sweep(CRASH, 8)]);
        assert_completes_at(completion, 25_133.333_333_333_336);
        assert_eq!((counts.duplicates, counts.lost), (0, 0));
    }

    #[test]
    fn 同値分割_冪等なしで8つの時刻の停止_なら_完了は変わらず1件が重複する() {
        let mut spec = batch();
        spec.stage.store.idempotent_effect = false;
        let (counts, completion) = run_backlog(&spec, &[sweep(CRASH, 8)]);
        assert_completes_at(completion, 18_466.666_666_666_71);
        assert_eq!((counts.duplicates, counts.lost), (1, 0));
    }

    /// ack は処理を始めた 00:30 に返るが、完了は、書き込みが揃う 03:35:11 である。
    /// 処理の途中で止まると、ack を返した 1 件の書き込みが届かない。再送もされないので、出力は揃わない (ADR-0055)。
    #[test]
    fn 同値分割_checkpointなしでackが先_なら_障害なしは3時間35分で_停止で1件が失われて完了しない() {
        let mut spec = batch_without_checkpoint();
        spec.stage.delivery.ack = raw::AckOrder::BeforeEffect;
        assert_completes_at(run_backlog(&spec, &[]).1, 12_911.111_111_111_11);
        let (counts, completion) = run_backlog(&spec, &[at(CRASH, 5_000.0)]);
        assert_eq!(completion, Completion::Never);
        assert_eq!((counts.duplicates, counts.lost), (0, 1));
    }

    /// 設計の「敵対レビューで直したこと」の系統 2。checker は `AlwaysCompletable` を `Holds` と言う構成。
    #[test]
    fn 同値分割_処理時間より短いvisibility_timeout_なら_仮定が4回破れて2件をあきらめる() {
        let mut spec = batch_without_checkpoint();
        spec.workload = raw::Workload::Backlog {
            items: 2.0,
            start: 1_800.0,
        };
        spec.stage.pool.replicas = 2.0;
        spec.stage.pool.concurrency = 2.0;
        spec.stage.delivery.max_attempts = 2.0;
        spec.stage.delivery.redelivery = raw::Redelivery::Visibility { timeout: 120.0 };
        let (counts, completion) = run_backlog(&spec, &[]);
        assert_eq!((counts.gave_up, counts.live_timeouts), (2, 4));
        assert_eq!(completion, Completion::Never);
    }
}

mod 空いた枠に待っている_item_を先頭から入れる {
    use crate::setup::{backlog, done_at, run_backlog};

    #[test]
    fn 境界値_枠の数とその1つ上のitem_なら_1周と2周で終わる() {
        let mut spec = backlog(2);
        assert_eq!(run_backlog(&spec, &[]).1, done_at(1_100.0));
        spec = backlog(3);
        assert_eq!(run_backlog(&spec, &[]).1, done_at(1_200.0));
        spec.stage.pool.concurrency = 2.0;
        assert_eq!(run_backlog(&spec, &[]).1, done_at(1_100.0));
        spec = backlog(5);
        spec.stage.pool.concurrency = 2.0;
        assert_eq!(run_backlog(&spec, &[]).1, done_at(1_200.0));
    }
}

mod 完了の時刻は_365_日までを返す {
    use slo_model::unvalidated::Workload;
    use slo_sim::Completion;

    use crate::setup::{backlog, done_at, run_backlog};

    #[test]
    fn 境界値_ちょうど365日とその1秒後に終わる_なら_1秒後だけ_after_max_seconds() {
        let mut spec = backlog(2);
        for (start, expected) in [
            (31_535_900.0, done_at(31_536_000.0)),
            (31_535_901.0, Completion::AfterMaxSeconds),
        ] {
            spec.workload = Workload::Backlog { items: 2.0, start };
            let (counts, completion) = run_backlog(&spec, &[]);
            assert_eq!((counts.succeeded, completion), (2, expected));
        }
    }
}

mod 処理役が止まると持っていた仕事だけが消え_timeout_で再送される {
    use slo_model::unvalidated::{Redelivery, ServiceTime};
    use slo_sim::Completion;

    use crate::setup::{CRASH, at, backlog, done_at, run_backlog};

    /// 1,000 に始まった仕事が消え、1,150 の timeout で再送され、100 秒かかる。
    #[test]
    fn 境界値_終わる1秒前と1秒後の停止_なら_1秒前だけ再送のぶん遅れる() {
        let spec = backlog(2);
        assert_eq!(
            run_backlog(&spec, &[at(CRASH, 1_099.0)]).1,
            done_at(1_250.0)
        );
        assert_eq!(
            run_backlog(&spec, &[at(CRASH, 1_101.0)]).1,
            done_at(1_100.0)
        );
    }

    #[test]
    fn 境界値_effectの1秒前と1秒後の停止_なら_1秒後だけ重複する() {
        let spec = backlog(2);
        assert_eq!(run_backlog(&spec, &[at(CRASH, 1_049.0)]).0.duplicates, 0);
        assert_eq!(run_backlog(&spec, &[at(CRASH, 1_051.0)]).0.duplicates, 1);
    }

    /// Item は 1 個。処理役 0、1、2 の順に渡り、1,000、1,150、1,300 に始まる。
    #[test]
    fn 状態遷移_仕事を持つ処理役が続けて止まる_なら_3回目で終わり届ける回数を使い切るとあきらめる()
    {
        let mut spec = backlog(1);
        spec.stage.pool.replicas = 4.0;
        let faults = [at(CRASH, 1_010.0), at(CRASH, 1_160.0), at(CRASH, 1_310.0)];
        let (counts, completion) = run_backlog(&spec, &faults[..2]);
        assert_eq!((counts.gave_up, completion), (0, done_at(1_400.0)));
        assert_eq!(counts.live_timeouts, 0);
        let (counts, completion) = run_backlog(&spec, &faults);
        assert_eq!((counts.gave_up, completion), (1, Completion::Never));
    }

    /// 1 件だけなので、障害なしの完了から 1 回目の処理時間、停止ありの完了から 2 回目の処理時間が分かる。
    #[test]
    fn 同値分割_処理時間が指数分布_なら_再送された仕事は別の時間かかる() {
        let mut spec = backlog(1);
        spec.stage.pool.service = ServiceTime::Exponential { mean: 100.0 };
        let service = |faults, started: f64| match run_backlog(&spec, faults).1 {
            Completion::At(at) => at.get() - started,
            other => panic!("{other:?}"),
        };
        let first = service(&[], 1_000.0);
        let second = service(&[at(CRASH, 1_000.0)], 1_150.0);
        assert!(
            second > 0.0 && (first - second).abs() > 1.0,
            "{first} {second}"
        );
    }

    #[test]
    fn 同値分割_全部の処理役が止まる_なら_結末が決まらない() {
        let (counts, completion) =
            run_backlog(&backlog(3), &[at(CRASH, 1_010.0), at(CRASH, 1_020.0)]);
        assert_eq!((counts.pending, counts.gave_up), (3, 0));
        assert_eq!(completion, Completion::Never);
    }

    /// `ClientRetry` は待っているあいだも数える。1,100 に始まる 2 件は、1,150 に timeout する。
    #[test]
    fn デシジョンテーブル_timeoutの数え方と待ち行列_なら_client_retryだけ待った仕事で起きる() {
        let mut spec = backlog(4);
        let (counts, completion) = run_backlog(&spec, &[]);
        assert_eq!((counts.live_timeouts, counts.duplicates), (0, 0));
        assert_eq!(completion, done_at(1_200.0));
        spec.stage.delivery.redelivery = Redelivery::ClientRetry { timeout: 150.0 };
        let (counts, completion) = run_backlog(&spec, &[]);
        assert_eq!((counts.live_timeouts, counts.duplicates), (2, 2));
        assert_eq!(completion, done_at(1_200.0));
    }

    /// あきらめたあとに ack が届いても、成功にはならない。
    #[test]
    fn 境界値_処理が終わる前と終わった後の_timeout_なら_前だけあきらめる() {
        let mut spec = backlog(2);
        spec.stage.delivery.max_attempts = 1.0;
        for (timeout, gave_up) in [(99.0, 2), (101.0, 0)] {
            spec.stage.delivery.redelivery = Redelivery::Visibility { timeout };
            let (counts, _) = run_backlog(&spec, &[]);
            assert_eq!((counts.gave_up, counts.live_timeouts), (gave_up, gave_up));
            assert_eq!(counts.succeeded, 2 - gave_up);
        }
    }
}

mod 同じ時刻のことは予約した順に起きる {
    use slo_model::unvalidated::Redelivery;

    use crate::setup::{CRASH, at, backlog, done_at, run_backlog};

    /// 障害は、全 Item の到着の次に予約する。期待値はプロトタイプの出力。
    #[test]
    fn 境界値_開始とeffectと終わりと同じ時刻の停止_なら_渡したあとeffectの前ackの前に止まる() {
        for (time, duplicates) in [(1_000.0, 0), (1_050.0, 0), (1_100.0, 1)] {
            let (counts, completion) = run_backlog(&backlog(2), &[at(CRASH, time)]);
            assert_eq!(
                (counts.duplicates, completion),
                (duplicates, done_at(1_250.0)),
                "{time}"
            );
        }
    }

    #[test]
    fn 境界値_処理時間と同じ長さの_timeout_なら_ackより先に起きる() {
        let mut spec = backlog(2);
        spec.stage.delivery.max_attempts = 1.0;
        spec.stage.delivery.redelivery = Redelivery::Visibility { timeout: 100.0 };
        let (counts, _) = run_backlog(&spec, &[]);
        assert_eq!((counts.gave_up, counts.live_timeouts), (2, 2));
    }
}

mod いちばん空いている処理役に渡す {
    use slo_model::unvalidated::AckOrder;

    use crate::setup::{CRASH, at, backlog, run_backlog};

    /// ack が先なので、止まった処理役が持っていた件数だけ失われる。
    #[test]
    fn 境界値_2件と3件を2台に渡す_なら_停止で失うのは1件と2件() {
        for (items, lost) in [(2, 1), (3, 2)] {
            let mut spec = backlog(items);
            spec.stage.pool.concurrency = 2.0;
            spec.stage.delivery.ack = AckOrder::BeforeEffect;
            assert_eq!(run_backlog(&spec, &[at(CRASH, 1_010.0)]).0.lost, lost);
        }
    }

    /// 処理役 1 だけが 1,100 に 1 枠空き、5 件目を受け取る。そのあと処理役 0 が止まる。
    #[test]
    fn 状態遷移_片方が先に空く_なら_次の仕事は空いた側に渡る() {
        let mut spec = backlog(5);
        spec.stage.pool.concurrency = 2.0;
        spec.stage.delivery.ack = AckOrder::BeforeEffect;
        let (counts, _) = run_backlog(&spec, &[at(CRASH, 1_010.0), at(CRASH, 1_110.0)]);
        assert_eq!((counts.succeeded, counts.lost), (5, 3));
    }
}

mod store_が応答しないあいだ_effect_は枠を持ったまま待つ {
    use slo_model::unvalidated::{AckOrder, Redelivery, StoreNodes};
    use slo_sim::Completion;

    use crate::setup::{CRASH, STORE, at, backlog, done_at, run_backlog};

    /// 1,040 に止まり、1,070 に戻る。1,050 の effect は 1,070 まで待ち、そこから 50 秒で終わる。
    #[test]
    fn デシジョンテーブル_effectの前と後のstoreの障害_なら_前だけ遅れる() {
        assert_eq!(
            run_backlog(&backlog(2), &[at(STORE, 1_040.0)]).1,
            done_at(1_120.0)
        );
        assert_eq!(
            run_backlog(&backlog(2), &[at(STORE, 1_060.0)]).1,
            done_at(1_100.0)
        );
        assert_eq!(
            run_backlog(&backlog(3), &[at(STORE, 1_040.0)]).1,
            done_at(1_220.0)
        );
    }

    #[test]
    fn 状態遷移_待っているあいだに処理役が止まる_なら_その仕事だけ再送される() {
        let faults = [at(STORE, 1_040.0), at(CRASH, 1_060.0)];
        let (counts, completion) = run_backlog(&backlog(2), &faults);
        assert_eq!((counts.duplicates, completion), (0, done_at(1_250.0)));
    }

    /// 完了は、書き込みが揃う時刻である。3 件目は 1,100 に始まり、1,200 に書き込む。ack は始めた時刻に返っている (ADR-0055)。
    /// Store が 1,090 から 30 秒止まると、1,100 の書き込みが 1,120 に遅れ、3 件目は 1,120 に始まって 1,220 に書き込む。
    #[test]
    fn 同値分割_ackが先でstoreが止まる_なら_effectが残るまで枠を空けない() {
        let mut spec = backlog(3);
        spec.stage.delivery.ack = AckOrder::BeforeEffect;
        assert_eq!(run_backlog(&spec, &[]).1, done_at(1_200.0));
        let (counts, completion) = run_backlog(&spec, &[at(STORE, 1_090.0)]);
        assert_eq!((counts.lost, completion), (0, done_at(1_220.0)));
    }

    /// 応答が戻らないので、2 件が枠をふさぐ。`ClientRetry` なら、待っている 1 件もあきらめる。
    #[test]
    fn デシジョンテーブル_1台のstoreが失われる_なら_visibilityは未決のままclient_retryはあきらめる()
    {
        let mut spec = backlog(3);
        spec.stage.store.nodes = StoreNodes::Single;
        let (counts, completion) = run_backlog(&spec, &[at(STORE, 1_040.0)]);
        assert_eq!((counts.pending, counts.live_timeouts), (3, 2));
        assert_eq!(completion, Completion::Never);
        spec.stage.delivery.redelivery = Redelivery::ClientRetry { timeout: 150.0 };
        let (counts, completion) = run_backlog(&spec, &[at(STORE, 1_040.0)]);
        assert_eq!((counts.gave_up, counts.live_timeouts), (3, 9));
        assert_eq!(completion, Completion::Never);
    }
}

mod 残った_node_にない_effect_は失われる {
    use slo_model::unvalidated::{Replication, StoreNodes};

    use crate::setup::{STORE, at, backlog, run_backlog, sweep};

    /// effect は 1,050。複製は 20 秒遅れて 1,070 に追いつく。ack は 1,100。
    #[test]
    fn 境界値_複製が追いつく1秒前と1秒後の障害_なら_1秒前だけ2件とも失われる() {
        let mut spec = backlog(2);
        spec.stage.store.nodes = StoreNodes::Standby {
            replication: Replication::Async { lag: 20.0 },
            failover: 5.0,
        };
        for (time, lost) in [(1_069.0, 2), (1_071.0, 0)] {
            let (counts, _) = run_backlog(&spec, &[at(STORE, time)]);
            assert_eq!((counts.succeeded, counts.lost), (2, lost), "{time}");
        }
    }

    #[test]
    fn 境界値_同期複製で障害が1回と2回_なら_2回目で全部失われる() {
        let faults = [at(STORE, 1_110.0), at(STORE, 1_150.0)];
        assert_eq!(run_backlog(&backlog(2), &faults[..1]).0.lost, 0);
        assert_eq!(run_backlog(&backlog(2), &faults).0.lost, 2);
    }

    /// 引き継ぎの途中に来た障害は、引き継ぎが終わった時点で起こす。引き継いだ node が失われるので、全部が失われる。
    /// 引き継ぎのあとに起きた 2 回目の障害より、軽くはならない (ADR-0056)。
    #[test]
    fn 状態遷移_引き継ぎの途中で2回目の障害の時刻が来る_なら_引き継ぎのあとの2回目と同じく全部失われる()
     {
        let faults = [at(STORE, 1_110.0), at(STORE, 1_120.0)];
        assert_eq!(run_backlog(&backlog(2), &faults).0.lost, 2);
        // 1 回だけなら、何も失われない。
        assert_eq!(run_backlog(&backlog(2), &[sweep(STORE, 1)]).0.lost, 0);
    }
}

mod 到着から閾値以内に成功した件数を_latency_の_slo_ごとに返す {
    use slo_model::unvalidated::Slo;

    use crate::setup::{backlog, latency, run_backlog};

    /// 3 件の所要時間は 100、100、200 秒。
    #[test]
    fn 境界値_所要時間ちょうどとその手前の閾値_なら_ちょうどを含む() {
        let mut spec = backlog(3);
        spec.slos = vec![
            latency(200.0),
            Slo::Completion {
                deadline: 1_200.0,
                on_time: None,
            },
            latency(99.0),
            latency(100.0),
        ];
        let (counts, _) = run_backlog(&spec, &[]);
        let within: Vec<_> = counts
            .within
            .iter()
            .map(|within| (within.threshold.get(), within.succeeded))
            .collect();
        assert_eq!(within, [(200.0, 3), (99.0, 0), (100.0, 2)]);
    }
}

mod sweep_は障害なしの実行時間を等分した時刻をすべて試し数ごとに最悪を返す {
    use proptest::prelude::*;
    use slo_model::unvalidated as raw;
    use slo_model::unvalidated::Redelivery;
    use slo_sim::{Completion, Counts};

    use crate::setup::{
        CRASH, STORE, at, backlog, config, done_at, latency, run_backlog, sweep, swept,
        worst_fault_times,
    };

    /// 障害なしなら 1,000 から 1,200。4 点は、両端を含めて等分した 1,000、1,066.67、1,133.33、1,200 である (ADR-0054)。
    /// 完了は 1,400、1,400、1,350、1,350。effect の時刻は各周の 50 秒なので、effect のあとに止まる 2 点目と 4 点目だけ重複する。
    /// 終わりの 1,200 の停止は、同じ時刻の完了より先に起きる。
    #[test]
    fn 同値分割_4件を4つの時刻_なら_最も遅い完了と重複の最大() {
        let (counts, completion) = run_backlog(&backlog(4), &[sweep(CRASH, 4)]);
        assert_eq!((counts.duplicates, completion), (1, done_at(1_400.0)));
        let times = [
            1_000.0,
            1_000.0 + 200.0 / 3.0,
            1_000.0 + 400.0 / 3.0,
            1_200.0,
        ];
        let each = times.map(|time| {
            let (counts, completion) = run_backlog(&backlog(4), &[at(CRASH, time)]);
            (counts.duplicates, completion)
        });
        let expected = [
            (0, done_at(1_400.0)),
            (1, done_at(1_400.0)),
            (0, done_at(1_350.0)),
            (1, done_at(1_350.0)),
        ];
        assert_eq!(each, expected);
        // 時刻ごとの完了も、試した順に返す。障害の頻度から、期限に間に合う割合を見積もるのに使う (ADR-0048)。
        assert_eq!(
            swept(&backlog(4), &[sweep(CRASH, 4)]),
            expected.map(|(_, completion)| completion)
        );
    }

    /// 2 点なら、始めと終わりを試す。`backlog(2)` は 1,000 に始まり、障害がなければ 1,100 に終わる。
    /// 始めの 1,000 に止まると、始めたばかりの 1 件が消える。終わりの 1,100 に止まると、終わる直前の 1 件が消える。
    /// どちらも、処理開始の 150 秒後に再送されて、1,250 に終わる。
    /// 終わりの停止が、同じ時刻の完了より後に起きるなら、何も遅れず 1,100 になる。そうはならない (ADR-0054)。
    #[test]
    fn 境界値_2点の_sweep_なら_始めと終わりを試し_終わりの停止は完了より先に起きる() {
        let spec = backlog(2);
        assert_eq!(run_backlog(&spec, &[]).1, done_at(1_100.0));
        assert_eq!(
            swept(&spec, &[sweep(CRASH, 2)]),
            [done_at(1_250.0), done_at(1_250.0)]
        );
        let ends = [1_000.0, 1_100.0].map(|time| run_backlog(&spec, &[at(CRASH, time)]).1);
        assert_eq!(ends, [done_at(1_250.0), done_at(1_250.0)]);
        // 同じ遅さなら、先に試した始めの時刻が残る。
        assert_eq!(worst_fault_times(&spec, &[sweep(CRASH, 2)]), [1_000.0]);
    }

    /// `backlog(2)` は 1,000 に始まり 1,100 に終わる。1 点だけ試すなら、始めの 1,000 で、そのときの完了を 1 つ返す。
    #[test]
    fn デシジョンテーブル_sweep_なしと固定の障害と1点の_sweep_と障害なしでも終わらない構成_なら_時刻ごとの完了は空と空と1つと空()
     {
        let mut spec = backlog(2);
        assert_eq!(swept(&spec, &[]), []);
        assert_eq!(swept(&spec, &[at(CRASH, 1_050.0)]), []);
        assert_eq!(swept(&spec, &[sweep(CRASH, 1)]), [done_at(1_250.0)]);
        spec.stage.delivery.max_attempts = 1.0;
        spec.stage.delivery.redelivery = Redelivery::Visibility { timeout: 50.0 };
        assert_eq!(swept(&spec, &[sweep(CRASH, 3)]), []);
    }

    #[test]
    fn 同値分割_障害なしでも終わらない_なら_障害なしの結果() {
        let mut spec = backlog(2);
        spec.stage.delivery.max_attempts = 1.0;
        spec.stage.delivery.redelivery = Redelivery::Visibility { timeout: 50.0 };
        let fault_free = run_backlog(&spec, &[]);
        assert_eq!(fault_free.1, Completion::Never);
        assert_eq!(run_backlog(&spec, &[sweep(CRASH, 3)]), fault_free);
    }

    /// `backlog(2)` は 1,000 に始まり 1,100 に終わる。1 点だけ試すなら、始めの 1,000 である。
    #[test]
    fn デシジョンテーブル_sweep_なしと1点の_sweep_と障害なしでも終わらない構成_なら_空とその1点の時刻と空()
     {
        let mut spec = backlog(2);
        assert_eq!(worst_fault_times(&spec, &[]), Vec::<f64>::new());
        assert_eq!(
            worst_fault_times(&spec, &[at(CRASH, 1_050.0)]),
            Vec::<f64>::new()
        );
        assert_eq!(worst_fault_times(&spec, &[sweep(CRASH, 1)]), [1_000.0]);
        spec.stage.delivery.max_attempts = 1.0;
        spec.stage.delivery.redelivery = Redelivery::Visibility { timeout: 50.0 };
        assert_eq!(
            worst_fault_times(&spec, &[sweep(CRASH, 3)]),
            Vec::<f64>::new()
        );
    }

    /// 遅いほうの完了。終わらない実行がいちばん悪い。
    fn later(a: Completion, b: Completion) -> Completion {
        match (a, b) {
            (Completion::At(x), Completion::At(y)) if x.get() < y.get() => b,
            (Completion::At(_), Completion::At(_)) | (Completion::Never, _) => a,
            _ => Completion::Never,
        }
    }

    fn assert_worst_of(
        worst: &(Counts, Completion),
        runs: &[(Counts, Completion)],
    ) -> Result<(), TestCaseError> {
        let most = |count: fn(&Counts) -> u32| runs.iter().map(|run| count(&run.0)).max();
        let least = |count: fn(&Counts) -> u32| runs.iter().map(|run| count(&run.0)).min();
        let (counts, completion) = worst;
        prop_assert_eq!(Some(counts.arrivals), least(|counts| counts.arrivals));
        prop_assert_eq!(Some(counts.succeeded), least(|counts| counts.succeeded));
        prop_assert_eq!(Some(counts.gave_up), most(|counts| counts.gave_up));
        prop_assert_eq!(Some(counts.pending), most(|counts| counts.pending));
        prop_assert_eq!(Some(counts.duplicates), most(|counts| counts.duplicates));
        prop_assert_eq!(Some(counts.lost), most(|counts| counts.lost));
        prop_assert_eq!(
            Some(counts.live_timeouts),
            most(|counts| counts.live_timeouts)
        );
        prop_assert_eq!(
            Some(counts.within[0].succeeded),
            least(|counts| counts.within[0].succeeded)
        );
        prop_assert_eq!(
            Some(*completion),
            runs.iter().map(|run| run.1).reduce(later)
        );
        Ok(())
    }

    proptest! {
        #![proptest_config(config())]

        #[test]
        fn 性質_任意の構成と固定の障害1つと等分の障害2つ_なら_すべての組を個別に走らせた最悪に等しい(
            items in 1..=5_u32,
            max_attempts in 1..=3_u32,
            effect_at in prop_oneof![Just(0.0), Just(0.3), Just(1.0)],
            visibility in prop_oneof![Just(80.0), Just(130.0)],
            fixed in 900.0..1_400.0_f64,
            crash_points in 1..=3_u32,
            store_points in 1..=3_u32,
        ) {
            let mut spec = backlog(items);
            spec.stage.delivery.max_attempts = max_attempts.into();
            spec.stage.delivery.ack = raw::AckOrder::AfterEffect { effect_at };
            spec.stage.delivery.redelivery = Redelivery::Visibility { timeout: visibility };
            spec.slos = vec![latency(150.0)];
            let Completion::At(end) = run_backlog(&spec, &[]).1 else {
                return Ok(());
            };
            // `faults` を置いた実行が、`end` より後に終わるなら、その時刻。終わらなければ `end` のまま。
            let extended = |faults: &[raw::TimedFault], end: f64| match run_backlog(&spec, faults).1 {
                Completion::At(at) => at.get().max(end),
                _ => end,
            };
            // 始めから `end` までを等分した点で、両端を含む。1 点なら、始めだけ。
            let times = |points: u32, end: f64| {
                (0..points).map(move |point| {
                    let share = f64::from(point) / f64::from((points - 1).max(1));
                    1_000.0 * (1.0 - share) + end * share
                })
            };
            // 停止の時刻は、固定の障害で延びた実行の終わりまでを試す。Store の障害の時刻は、停止でさらに延びた終わりまでを試す (ADR-0060)。
            let after_fixed = extended(&[at(CRASH, fixed)], end.get());
            let pairs: Vec<_> = times(crash_points, after_fixed)
                .flat_map(|crash| {
                    let after_crash = extended(&[at(CRASH, fixed), at(CRASH, crash)], after_fixed);
                    times(store_points, after_crash).map(move |store| (crash, store))
                })
                .collect();
            let runs: Vec<_> = pairs
                .iter()
                .map(|&(crash, store)| {
                    run_backlog(&spec, &[at(CRASH, fixed), at(CRASH, crash), at(STORE, store)])
                })
                .collect();
            let faults = [sweep(CRASH, crash_points), at(CRASH, fixed), sweep(STORE, store_points)];
            assert_worst_of(&run_backlog(&spec, &faults), &runs)?;

            // 完了がいちばん遅い組のうち、先に試した組の時刻。固定の障害の時刻は入らない。
            let mut latest = 0;
            for (index, run) in runs.iter().enumerate() {
                if later(runs[latest].1, run.1) != runs[latest].1 {
                    latest = index;
                }
            }
            let (crash, store) = pairs[latest];
            prop_assert_eq!(worst_fault_times(&spec, &faults), vec![crash, store]);

            // 時刻の組ごとの完了は、個別に走らせた完了を、試した順に並べたもの。
            let each: Vec<_> = runs.iter().map(|run| run.1).collect();
            prop_assert_eq!(swept(&spec, &faults), each);
        }
    }
}

mod 重ねた_sweep_は_前の障害で延びた実行の終わりまでを試す {
    use crate::setup::{CRASH, at, backlog, done_at, run_backlog, sweep, swept, worst_fault_times};

    /// 3 台が 1 件ずつ、3 件を処理する。1 件は 100 秒で、障害がなければ 1,000 から 1,100。処理開始の 150 秒後に再送する。
    fn spec() -> slo_model::unvalidated::Spec {
        let mut spec = backlog(3);
        spec.stage.pool.replicas = 3.0;
        spec.faults.processor_crashes = 2.0;
        spec
    }

    /// 1 つ目の停止で、1 件が 1,150 に再送され、実行は 1,250 まで延びる。2 つ目の停止は、1,000 から 1,250 までを試す。
    /// 2 つ目が、やり直しの終わる直前の 1,250 に起きると、その 1 件がもういちど消え、1,300 に再送されて 1,400 に終わる。
    /// 障害のない実行の 1,100 までしか試さないと、いちばん遅いのは、2 件が同時に消える 1,350 で、1,400 を見逃す (ADR-0060)。
    #[test]
    fn 同値分割_停止の_sweep_を2つ重ねる_なら_やり直しの最中の停止まで試して最悪は1400() {
        let stacked = [sweep(CRASH, 2), sweep(CRASH, 2)];
        assert_eq!(run_backlog(&spec(), &stacked).1, done_at(1_400.0));
        assert_eq!(
            swept(&spec(), &stacked),
            [1_350.0, 1_400.0, 1_350.0, 1_400.0].map(done_at)
        );
        assert_eq!(worst_fault_times(&spec(), &stacked), [1_000.0, 1_250.0]);
        // 個別に走らせた結果と同じ。
        for (first, second, end) in [
            (1_000.0, 1_000.0, 1_350.0),
            (1_000.0, 1_250.0, 1_400.0),
            (1_100.0, 1_000.0, 1_350.0),
            (1_100.0, 1_250.0, 1_400.0),
        ] {
            let faults = [at(CRASH, first), at(CRASH, second)];
            assert_eq!(
                run_backlog(&spec(), &faults).1,
                done_at(end),
                "{first} {second}"
            );
        }
    }

    /// 時刻を決めた障害で延びた分も、`Sweep` が試す。1,050 の停止で、実行は 1,250 まで延びる。
    #[test]
    fn 同値分割_時刻を決めた停止と停止の_sweep_なら_延びた終わりまでを試して最悪は1400() {
        let faults = [at(CRASH, 1_050.0), sweep(CRASH, 2)];
        assert_eq!(swept(&spec(), &faults), [1_350.0, 1_400.0].map(done_at));
        assert_eq!(worst_fault_times(&spec(), &faults), [1_250.0]);
    }

    /// `Sweep` が 1 つだけなら、これまでどおり、障害のない実行の始めから終わりまでを試す。
    #[test]
    fn 同値分割_sweep_が1つ_なら_障害のない実行の両端を試す() {
        assert_eq!(worst_fault_times(&spec(), &[sweep(CRASH, 2)]), [1_000.0]);
        assert_eq!(
            swept(&spec(), &[sweep(CRASH, 2)]),
            [1_250.0, 1_250.0].map(done_at)
        );
    }
}
