mod 値の型の受理範囲と合わせて届ける回数が_u32_に収まる {
    use slo_model::{Attempts, Rate};
    use slo_sim::RunLimit;

    #[test]
    fn 境界値_openの件数_なら_到着率の上限と秒数の積に等しく_attemptsの上限を掛けても収まる() {
        let limit = RunLimit::OPEN;
        assert_eq!(limit.seconds(), 3_600);
        assert_eq!(
            f64::from(limit.arrivals()),
            Rate::MAX.get() * f64::from(limit.seconds())
        );
        assert_eq!(
            limit.arrivals().checked_mul(Attempts::MAX.get()),
            Some(360_000_000)
        );
    }
}

mod open_を超える上限を断る {
    use slo_sim::RunLimit;

    #[test]
    fn 境界値_openとその1つ上と0_なら_1つ上だけ_none() {
        let accepts = |seconds, arrivals| {
            RunLimit::try_new(seconds, arrivals)
                .map(|limit| (limit.seconds(), limit.arrivals()) == (seconds, arrivals))
        };
        assert_eq!(accepts(3_600, 36_000_000), Some(true));
        assert_eq!(accepts(3_601, 36_000_000), None);
        assert_eq!(accepts(3_600, 36_000_001), None);
        assert_eq!(accepts(0, 0), Some(true));
    }
}
