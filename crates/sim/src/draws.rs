use slo_kernel::ItemId;
use slo_model::{Attempts, Rate, ServiceTime};

/// SplitMix64。`index` 番目の出力を、手前の出力を作らずに計算する。
///
/// 参照実装は <https://prng.di.unimi.it/splitmix64.c>。
fn splitmix64(seed: u64, index: u64) -> u64 {
    let steps = index.wrapping_add(1);
    let mut z = seed.wrapping_add(steps.wrapping_mul(0x9e37_79b9_7f4a_7c15));
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

/// 平均 `mean` の指数分布の値。
fn exponential(bits: u64, mean: f64) -> f64 {
    // 1.0 のビット列の仮数に上位 52 ビットを置くと、1 以上 2 未満の一様な値になる。`log` に 0 を渡さない。
    let one_to_two = f64::from_bits(1.0_f64.to_bits() + (bits >> 12));
    -mean * libm::log(2.0 - one_to_two)
}

/// 到着の間隔と処理時間。
///
/// 値は、Item の番号と何回目の attempt かだけで決まる。起きる順にはよらない。
/// 障害や `max_attempts` だけが違う実行では、同じ Item が同じ時刻に到着し、同じ attempt が同じ時間かかる。
#[derive(Clone, Copy)]
pub(crate) struct Draws {
    seed: u32,
}

impl Draws {
    pub(crate) fn new(seed: u32) -> Draws {
        Draws { seed }
    }

    /// 1 つ前の Item が到着してから、`item` が到着するまでの時間。
    pub(crate) fn gap(self, item: ItemId, rate: Rate) -> f64 {
        exponential(self.bits(item, 0), 1.0 / rate.get())
    }

    /// `item` の `nth` 回目の attempt にかかる時間。
    pub(crate) fn service(self, item: ItemId, nth: Attempts, time: ServiceTime) -> f64 {
        match time {
            ServiceTime::Exponential { mean } => {
                exponential(self.bits(item, nth.get()), mean.get())
            }
            ServiceTime::Fixed(time) => time.get(),
        }
    }

    /// Item ごとに、間隔の 1 個と、attempt の上限の個数を割り当てる。
    fn bits(self, item: ItemId, slot: u32) -> u64 {
        let per_item = u64::from(Attempts::MAX.get()) + 1;
        splitmix64(
            self.seed.into(),
            u64::from(item.0) * per_item + u64::from(slot),
        )
    }
}

#[cfg(test)]
mod splitmix64 {
    mod 参照実装の出力列と一致する {
        use crate::draws::splitmix64;

        /// 期待値は <https://rosettacode.org/wiki/Pseudo-random_numbers/Splitmix64>。
        #[test]
        fn 同値分割_seedが1234567_なら_公開された5つの出力() {
            assert_eq!(
                [0, 1, 2, 3, 4].map(|index| splitmix64(1_234_567, index)),
                [
                    6_457_827_717_110_365_317,
                    3_203_168_211_198_807_973,
                    9_817_491_932_198_370_423,
                    4_593_380_528_125_082_431,
                    16_408_922_859_458_223_821,
                ]
            );
        }

        /// 期待値は `rand_xoshiro` のテスト。参照実装を走らせた出力だと書いてある。
        #[test]
        fn 同値分割_seedが64ビット_なら_公開された10個の出力() {
            assert_eq!(
                [0, 1, 2, 3, 4, 5, 6, 7, 8, 9]
                    .map(|index| splitmix64(1_477_776_061_723_855_037, index)),
                [
                    1_985_237_415_132_408_290,
                    2_979_275_885_539_914_483,
                    13_511_426_838_097_143_398,
                    8_488_337_342_461_049_707,
                    15_141_737_807_933_549_159,
                    17_093_170_987_380_407_015,
                    16_389_528_042_912_955_399,
                    13_177_319_091_862_933_652,
                    10_841_969_400_225_389_492,
                    17_094_824_097_954_834_098,
                ]
            );
        }
    }
}

#[cfg(test)]
mod gap_service {
    use slo_kernel::ItemId;
    use slo_model::{Attempts, Rate, Seconds, ServiceTime};

    use crate::draws::Draws;

    /// 平均が 1 の指数分布。
    fn gap(seed: u32, item: u32) -> f64 {
        Draws::new(seed).gap(ItemId(item), Rate::try_new(1.0).unwrap())
    }

    fn service(seed: u32, item: u32, nth: u32) -> f64 {
        let nth = Attempts::try_new(nth).unwrap();
        let mean = Seconds::try_new(1.0).unwrap();
        Draws::new(seed).service(ItemId(item), nth, ServiceTime::Exponential { mean })
    }

    mod 生成器の出力を1つずつ指数分布の値にする {
        use super::{gap, service};

        /// 期待値は、公開された出力 x から Python で計算した -ln(1 - floor(x / 2^12) / 2^52)。
        #[test]
        fn 同値分割_最初のitemの間隔と4回の処理時間_なら_公開された5つの出力の値() {
            let expected = [
                0.430_905_295_921_187_8,
                0.190_729_722_560_363_47,
                0.759_730_038_597_430_8,
                0.286_359_823_518_042,
                2.203_006_677_070_138_4,
            ];
            let actual = [
                gap(1_234_567, 0),
                service(1_234_567, 0, 1),
                service(1_234_567, 0, 2),
                service(1_234_567, 0, 3),
                service(1_234_567, 0, 4),
            ];
            for (actual, expected) in actual.into_iter().zip(expected) {
                assert!((actual - expected).abs() < 1e-15, "{actual} {expected}");
            }
        }
    }

    mod 違うseedと_item_と_attempt_には違う値を割り当てる {
        use std::collections::BTreeSet;

        use super::{gap, service};

        #[test]
        fn デシジョンテーブル_seedが3つとitemが100個とattemptが10回_なら_3300個の値がすべて違う() {
            let values: BTreeSet<_> = (0..3)
                .flat_map(|seed| (0..100).map(move |item| (seed, item)))
                .flat_map(|(seed, item)| {
                    (1..=10)
                        .map(move |attempt| service(seed, item, attempt))
                        .chain([gap(seed, item)])
                })
                .map(f64::to_bits)
                .collect();
            assert_eq!(values.len(), 3_300);
        }
    }
}
