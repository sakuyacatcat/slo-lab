use std::fmt;

use crate::spec::Fault;
use crate::value::OutOfRange;

#[derive(Clone, Debug, PartialEq)]
pub struct SpecError {
    pub path: Path,
    pub violation: Violation,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Violation {
    Value(OutOfRange),
    /// 型は 0 を受け入れるが、この項目は受け入れない。
    Zero,
    PeakBelowNormal,
    /// この項目は、`Spec` の workload のもとでは意味を持たない。
    WorkloadMismatch,
    FaultsExceedBounds(Fault),
    /// SLO があるのに、それを測る場面がない。
    NoScenario,
    /// 場面の数が、走らせられる数を超える (ADR-0038)。
    TooManyScenarios,
    /// 1 つの場面の `Sweep` の時刻の組が、走らせられる数を超える。
    TooManySweepRuns,
    /// `Workload::Backlog` の全場面で届ける回数が、走らせられる数を超える。
    TooMuchWork,
    /// 障害の回数の上限が、調べられる数を超える (ADR-0059)。
    TooManyFaults,
    /// SLO の数が、測れる数を超える (ADR-0059)。
    TooManySlos,
}

/// 項目の場所。`scenarios[2].faults[0].at` の形で表示する。
#[derive(Clone, Debug, PartialEq)]
pub struct Path(Vec<Segment>);

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Segment {
    Field(&'static str),
    Index(usize),
}

impl SpecError {
    pub(crate) fn here(violation: Violation) -> SpecError {
        SpecError {
            path: Path(Vec::new()),
            violation,
        }
    }

    /// 場所の先頭に、1 つ外側の区切りを足す。
    pub(crate) fn within(mut self, segment: Segment) -> SpecError {
        self.path.0.insert(0, segment);
        self
    }
}

impl fmt::Display for Path {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (position, segment) in self.0.iter().enumerate() {
            match segment {
                Segment::Field(name) if position == 0 => write!(f, "{name}")?,
                Segment::Field(name) => write!(f, ".{name}")?,
                Segment::Index(index) => write!(f, "[{index}]")?,
            }
        }
        Ok(())
    }
}
