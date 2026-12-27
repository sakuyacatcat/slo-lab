/// `Workload::Open` の 1 回の実行の上限 (ADR-0023)。
///
/// `Workload::Backlog` には要らない。届ける回数が、Item の数と `max_attempts` の積で終わる。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RunLimit {
    seconds: u32,
    arrivals: u32,
}

impl RunLimit {
    /// 3,600 秒と、`Rate::MAX` でその秒数に到着する件数。`Attempts::MAX` を掛けても `u32` に収まる。
    pub const OPEN: RunLimit = RunLimit {
        seconds: 3_600,
        arrivals: 36_000_000,
    };

    /// ブラウザで走らせる上限。設計が「回復しない」と答えるまでに観測した 600 秒と、`Rate::MAX` でその秒数に到着する件数。
    pub const BROWSER: RunLimit = RunLimit {
        seconds: 600,
        arrivals: 6_000_000,
    };

    /// `OPEN` のどちらかを超える値には `None` を返す。
    pub fn try_new(seconds: u32, arrivals: u32) -> Option<RunLimit> {
        (seconds <= Self::OPEN.seconds && arrivals <= Self::OPEN.arrivals)
            .then_some(RunLimit { seconds, arrivals })
    }

    pub fn seconds(self) -> u32 {
        self.seconds
    }

    pub fn arrivals(self) -> u32 {
        self.arrivals
    }
}

#[cfg(test)]
mod run_limit_browser {
    mod 設計が観測した長さとその間に到着しうる件数で止める {
        use slo_model::Rate;

        use crate::limit::RunLimit;

        /// 600 秒は `docs/design.md` の「Availability SLO の答え方」にある。
        #[test]
        fn 同値分割_browser_なら_600秒と到着率の上限を掛けた件数で_openを超えない() {
            let limit = RunLimit::BROWSER;
            assert_eq!(limit.seconds(), 600);
            assert_eq!(f64::from(limit.arrivals()), Rate::MAX.get() * 600.0);
            assert_eq!(
                RunLimit::try_new(limit.seconds(), limit.arrivals()),
                Some(limit)
            );
        }
    }
}
