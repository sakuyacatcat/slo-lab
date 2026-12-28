#[cfg(test)]
mod property {
    use proptest::test_runner::{Config, RngSeed};

    /// 環境変数 `PROPTEST_RNG_SEED` と `PROPTEST_CASES` は、この設定より優先される。
    pub fn config() -> Config {
        Config {
            rng_seed: RngSeed::Fixed(20_261_225),
            failure_persistence: None,
            ..Config::default()
        }
    }
}

#[cfg(test)]
mod seconds_new {
    mod 有限で0以上31536000以下の数だけを受け入れる {
        use proptest::prelude::*;
        use slo_model::{OutOfRange, Seconds};

        use crate::property::config;

        fn new(value: f64) -> Result<f64, OutOfRange> {
            Seconds::try_new(value).map(Seconds::get)
        }

        #[test]
        fn 境界値_0_なら_ok() {
            assert_eq!(new(0.0), Ok(0.0));
        }

        #[test]
        fn 境界値_0より僅かに小さい値_なら_out_of_range() {
            assert_eq!(new(0.0_f64.next_down()), Err(OutOfRange::Seconds));
        }

        #[test]
        fn 境界値_31536000_なら_ok() {
            assert_eq!(new(31_536_000.0), Ok(31_536_000.0));
        }

        #[test]
        fn 境界値_31536000より僅かに大きい値_なら_out_of_range() {
            assert_eq!(new(31_536_000.0_f64.next_up()), Err(OutOfRange::Seconds));
        }

        #[test]
        fn 同値分割_300ミリ秒_なら_ok() {
            assert_eq!(new(0.3), Ok(0.3));
        }

        #[test]
        fn 同値分割_nan_なら_out_of_range() {
            assert_eq!(new(f64::NAN), Err(OutOfRange::Seconds));
        }

        #[test]
        fn 同値分割_無限大_なら_out_of_range() {
            assert_eq!(new(f64::INFINITY), Err(OutOfRange::Seconds));
        }

        proptest! {
            #![proptest_config(config())]

            #[test]
            fn 性質_0以上31536000以下の任意の値_なら_ok_で元の値を返す(value in 0.0..=31_536_000.0) {
                prop_assert_eq!(new(value), Ok(value));
            }

            #[test]
            fn 性質_0未満か31536000を超える任意の値_なら_out_of_range(value in prop_oneof![f64::MIN..0.0, 31_536_000.0_f64.next_up()..=f64::MAX]) {
                prop_assert_eq!(new(value), Err(OutOfRange::Seconds));
            }
        }
    }
}

#[cfg(test)]
mod per_year_new {
    mod 有限で0以上1000000以下の数だけを受け入れる {
        use proptest::prelude::*;
        use slo_model::{OutOfRange, PerYear};

        use crate::property::config;

        fn new(value: f64) -> Result<f64, OutOfRange> {
            PerYear::try_new(value).map(PerYear::get)
        }

        /// 0 は、起きない障害である。
        #[test]
        fn 境界値_0_なら_ok() {
            assert_eq!(new(0.0), Ok(0.0));
        }

        #[test]
        fn 境界値_0より僅かに小さい値_なら_out_of_range() {
            assert_eq!(new(-f64::MIN_POSITIVE), Err(OutOfRange::PerYear));
        }

        #[test]
        fn 境界値_1000000_なら_ok() {
            assert_eq!(new(1_000_000.0), Ok(1_000_000.0));
        }

        #[test]
        fn 境界値_1000000より僅かに大きい値_なら_out_of_range() {
            assert_eq!(new(1_000_000.0_f64.next_up()), Err(OutOfRange::PerYear));
        }

        /// 0.5 は、2 年に 1 回である。
        #[test]
        fn 同値分割_年に0_5回_なら_ok() {
            assert_eq!(new(0.5), Ok(0.5));
        }

        #[test]
        fn 同値分割_nan_なら_out_of_range() {
            assert_eq!(new(f64::NAN), Err(OutOfRange::PerYear));
        }

        #[test]
        fn 同値分割_無限大_なら_out_of_range() {
            assert_eq!(new(f64::INFINITY), Err(OutOfRange::PerYear));
        }

        proptest! {
            #![proptest_config(config())]

            #[test]
            fn 性質_0以上1000000以下の任意の値_なら_ok_で元の値を返す(value in 0.0..=1_000_000.0) {
                prop_assert_eq!(new(value), Ok(value));
            }

            #[test]
            fn 性質_0未満か1000000を超える任意の値_なら_out_of_range(value in prop_oneof![f64::MIN..0.0, 1_000_000.0_f64.next_up()..=f64::MAX]) {
                prop_assert_eq!(new(value), Err(OutOfRange::PerYear));
            }
        }
    }
}

#[cfg(test)]
mod per_year_within {
    mod 期間のあいだに起きる見込みの回数を返す {
        use slo_model::{PerYear, Seconds};

        fn within(per_year: f64, seconds: f64) -> f64 {
            let per_year = PerYear::try_new(per_year).expect("受理範囲の中");
            per_year.within(Seconds::try_new(seconds).expect("受理範囲の中"))
        }

        /// 1 年は 365 日。30 日は、その 30/365 である。
        #[test]
        fn デシジョンテーブル_年に12回で期間が365日と30日と0秒_なら_12回と12かける30割る365回と0回()
        {
            let day = 86_400.0;
            assert_eq!(within(12.0, 365.0 * day), 12.0);
            assert_eq!(within(12.0, 30.0 * day), 12.0 * 30.0 / 365.0);
            assert_eq!(within(12.0, 0.0), 0.0);
        }

        #[test]
        fn 境界値_年に0回_なら_どの期間でも0回() {
            assert_eq!(within(0.0, 2_592_000.0), 0.0);
        }

        #[test]
        fn 同値分割_1年の秒数_なら_365日() {
            assert_eq!(PerYear::YEAR.get(), 365.0 * 86_400.0);
        }
    }
}

#[cfg(test)]
mod rate_new {
    mod 有限で0より大きく10000以下の数だけを受け入れる {
        use proptest::prelude::*;
        use slo_model::{OutOfRange, Rate};

        use crate::property::config;

        fn new(value: f64) -> Result<f64, OutOfRange> {
            Rate::try_new(value).map(Rate::get)
        }

        #[test]
        fn 境界値_0_なら_out_of_range() {
            assert_eq!(new(0.0), Err(OutOfRange::Rate));
        }

        #[test]
        fn 境界値_0より僅かに大きい値_なら_ok() {
            assert_eq!(new(0.0_f64.next_up()), Ok(0.0_f64.next_up()));
        }

        #[test]
        fn 境界値_10000_なら_ok() {
            assert_eq!(new(10_000.0), Ok(10_000.0));
        }

        #[test]
        fn 境界値_10000より僅かに大きい値_なら_out_of_range() {
            assert_eq!(new(10_000.0_f64.next_up()), Err(OutOfRange::Rate));
        }

        #[test]
        fn 同値分割_毎秒450件_なら_ok() {
            assert_eq!(new(450.0), Ok(450.0));
        }

        #[test]
        fn 同値分割_nan_なら_out_of_range() {
            assert_eq!(new(f64::NAN), Err(OutOfRange::Rate));
        }

        #[test]
        fn 同値分割_無限大_なら_out_of_range() {
            assert_eq!(new(f64::INFINITY), Err(OutOfRange::Rate));
        }

        proptest! {
            #![proptest_config(config())]

            #[test]
            fn 性質_0より大きく10000以下の任意の値_なら_ok_で元の値を返す(value in 0.0_f64.next_up()..=10_000.0) {
                prop_assert_eq!(new(value), Ok(value));
            }

            #[test]
            fn 性質_0以下か10000を超える任意の値_なら_out_of_range(value in prop_oneof![f64::MIN..=0.0, 10_000.0_f64.next_up()..=f64::MAX]) {
                prop_assert_eq!(new(value), Err(OutOfRange::Rate));
            }
        }
    }
}

#[cfg(test)]
mod ratio_new {
    mod 有限で0以上1以下の数だけを受け入れる {
        use proptest::prelude::*;
        use slo_model::{OutOfRange, Ratio};

        use crate::property::config;

        fn new(value: f64) -> Result<f64, OutOfRange> {
            Ratio::try_new(value).map(Ratio::get)
        }

        #[test]
        fn 境界値_0_なら_ok() {
            assert_eq!(new(0.0), Ok(0.0));
        }

        #[test]
        fn 境界値_0より僅かに小さい値_なら_out_of_range() {
            assert_eq!(new(0.0_f64.next_down()), Err(OutOfRange::Ratio));
        }

        #[test]
        fn 境界値_1_なら_ok() {
            assert_eq!(new(1.0), Ok(1.0));
        }

        #[test]
        fn 境界値_1より僅かに大きい値_なら_out_of_range() {
            assert_eq!(new(1.0_f64.next_up()), Err(OutOfRange::Ratio));
        }

        #[test]
        fn 同値分割_百分率の99_95_なら_out_of_range() {
            assert_eq!(new(99.95), Err(OutOfRange::Ratio));
        }

        #[test]
        fn 同値分割_nan_なら_out_of_range() {
            assert_eq!(new(f64::NAN), Err(OutOfRange::Ratio));
        }

        #[test]
        fn 同値分割_無限大_なら_out_of_range() {
            assert_eq!(new(f64::INFINITY), Err(OutOfRange::Ratio));
        }

        proptest! {
            #![proptest_config(config())]

            #[test]
            fn 性質_0以上1以下の任意の値_なら_ok_で元の値を返す(value in 0.0..=1.0) {
                prop_assert_eq!(new(value), Ok(value));
            }

            #[test]
            fn 性質_0未満か1を超える任意の値_なら_out_of_range(value in prop_oneof![f64::MIN..0.0, 1.0_f64.next_up()..=f64::MAX]) {
                prop_assert_eq!(new(value), Err(OutOfRange::Ratio));
            }
        }
    }
}

#[cfg(test)]
mod count_new {
    mod 零以上1000000以下の整数だけを受け入れる {
        use proptest::prelude::*;
        use slo_model::{Count, OutOfRange};

        use crate::property::config;

        fn new(value: u32) -> Result<u32, OutOfRange> {
            Count::try_new(value).map(Count::get)
        }

        #[test]
        fn 境界値_0_なら_ok() {
            assert_eq!(new(0), Ok(0));
        }

        #[test]
        fn 境界値_1000000_なら_ok() {
            assert_eq!(new(1_000_000), Ok(1_000_000));
        }

        #[test]
        fn 境界値_1000001_なら_out_of_range() {
            assert_eq!(new(1_000_001), Err(OutOfRange::Count));
        }

        #[test]
        fn 同値分割_3_なら_ok() {
            assert_eq!(new(3), Ok(3));
        }

        proptest! {
            #![proptest_config(config())]

            #[test]
            fn 性質_0以上1000000以下の任意の値_なら_ok_で元の値を返す(value in 0..=1_000_000_u32) {
                prop_assert_eq!(new(value), Ok(value));
            }

            #[test]
            fn 性質_1000000を超える任意の値_なら_out_of_range(value in 1_000_001..=u32::MAX) {
                prop_assert_eq!(new(value), Err(OutOfRange::Count));
            }
        }
    }
}

#[cfg(test)]
mod attempts_new {
    mod 一以上10以下の整数だけを受け入れる {
        use proptest::prelude::*;
        use slo_model::{Attempts, OutOfRange};

        use crate::property::config;

        fn new(value: u32) -> Result<u32, OutOfRange> {
            Attempts::try_new(value).map(Attempts::get)
        }

        #[test]
        fn 境界値_0_なら_out_of_range() {
            assert_eq!(new(0), Err(OutOfRange::Attempts));
        }

        #[test]
        fn 境界値_1_なら_ok() {
            assert_eq!(new(1), Ok(1));
        }

        #[test]
        fn 境界値_10_なら_ok() {
            assert_eq!(new(10), Ok(10));
        }

        #[test]
        fn 境界値_11_なら_out_of_range() {
            assert_eq!(new(11), Err(OutOfRange::Attempts));
        }

        #[test]
        fn 同値分割_5_なら_ok() {
            assert_eq!(new(5), Ok(5));
        }

        proptest! {
            #![proptest_config(config())]

            #[test]
            fn 性質_1以上10以下の任意の値_なら_ok_で元の値を返す(value in 1..=10_u32) {
                prop_assert_eq!(new(value), Ok(value));
            }

            #[test]
            fn 性質_0か10を超える任意の値_なら_out_of_range(value in prop_oneof![Just(0), 11..=u32::MAX]) {
                prop_assert_eq!(new(value), Err(OutOfRange::Attempts));
            }
        }
    }
}

#[cfg(test)]
mod largest_deliveries {
    use slo_model::Attempts;

    /// 届ける回数の合計の最大値。timeout の回数は、これを超えない。
    fn largest_deliveries(items: f64) -> f64 {
        items * f64::from(Attempts::MAX.get())
    }

    mod 受理範囲の上限どうしの積が_u32_に収まる {
        use slo_model::{Count, Rate};

        use super::largest_deliveries;

        /// `Open` の 1 回の実行の長さの上限。計画の P8 が守る (ADR-0023)。
        const LONGEST_OPEN_RUN_SECONDS: f64 = 3_600.0;

        #[test]
        fn 境界値_open_の到着率と実行の長さとmax_attemptsが上限_なら_u32の最大値以下() {
            let deliveries = largest_deliveries(Rate::MAX.get() * LONGEST_OPEN_RUN_SECONDS);
            assert!(deliveries <= f64::from(u32::MAX), "{deliveries}");
        }

        #[test]
        fn 境界値_backlog_のitemの数とmax_attemptsが上限_なら_u32の最大値以下() {
            let deliveries = largest_deliveries(f64::from(Count::MAX.get()));
            assert!(deliveries <= f64::from(u32::MAX), "{deliveries}");
        }
    }
}

#[cfg(test)]
mod whole {
    mod u32_のどれかと等しい数だけを整数にする {
        use slo_model::whole;

        #[test]
        fn 境界値_0と_u32_の最大値とその1つ上_なら_その整数と_none() {
            assert_eq!(whole(0.0), Some(0));
            assert_eq!(whole(4_294_967_295.0), Some(u32::MAX));
            assert_eq!(whole(4_294_967_296.0), None);
        }

        #[test]
        fn 同値分割_小数と負の数と無限大と_nan_なら_none() {
            for number in [2.5, -1.0, f64::INFINITY, f64::NAN] {
                assert_eq!(whole(number), None, "{number}");
            }
        }

        #[test]
        fn 同値分割_負の0_なら_0() {
            assert_eq!(whole(-0.0), Some(0));
        }
    }
}
