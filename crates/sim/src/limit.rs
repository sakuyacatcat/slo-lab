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
