use slo_model::Attempts;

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

    /// ブラウザで 1 回の実行が届ける回数の上限。初回と再送を合わせて数える。
    const BROWSER_DELIVERIES: u32 = 600_000;

    /// 初回を含めて `max_attempts` 回まで届ける構成を、ブラウザで走らせる上限 (ADR-0038)。
    ///
    /// 600 秒は、設計が「回復しない」と答えるまでに観測した長さである。
    /// 到着の件数は、どの Item も `max_attempts` 回届けても、届ける回数が 60 万を超えない数にする。
    /// 届ける回数が、時間とメモリを決めるからである。
    pub fn browser(max_attempts: Attempts) -> RunLimit {
        RunLimit {
            seconds: 600,
            arrivals: Self::BROWSER_DELIVERIES / max_attempts.get(),
        }
    }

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
    mod 届ける回数が60万を超えない件数で止める {
        use slo_model::Attempts;

        use crate::limit::RunLimit;

        /// 届ける回数が受理範囲の外なら `None`。
        fn browser(max_attempts: u32) -> Option<RunLimit> {
            Attempts::try_new(max_attempts).ok().map(RunLimit::browser)
        }

        fn seconds_and_arrivals(max_attempts: u32) -> Option<(u32, u32)> {
            browser(max_attempts).map(|limit| (limit.seconds(), limit.arrivals()))
        }

        /// 600 秒は `docs/design.md` の「Availability SLO の答え方」にある。
        #[test]
        fn 境界値_届ける回数が1回と2回と10回_なら_600秒で到着は60万件と30万件と6万件() {
            for (max_attempts, arrivals) in [(1, 600_000), (2, 300_000), (10, 60_000)] {
                assert_eq!(seconds_and_arrivals(max_attempts), Some((600, arrivals)));
            }
        }

        /// 割り切れないときは、切り捨てる。届ける回数は 60 万を超えない。
        #[test]
        fn 同値分割_届ける回数が7回_なら_到着は85714件で積は60万以下() {
            assert_eq!(seconds_and_arrivals(7), Some((600, 85_714)));
            let deliveries = browser(7).map(|limit| limit.arrivals() * 7);
            // 1 件増やすと、60 万を超える。
            assert_eq!(deliveries, Some(599_998));
        }

        #[test]
        fn 同値分割_どの回数_なら_open_を超えない() {
            for max_attempts in 1..=10 {
                let limit = browser(max_attempts);
                assert!(limit.is_some());
                assert_eq!(
                    limit.and_then(|limit| RunLimit::try_new(limit.seconds(), limit.arrivals())),
                    limit
                );
            }
        }
    }
}
