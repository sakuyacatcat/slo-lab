/// 受理範囲の外の値。variant は、値を断った型を示す。
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum OutOfRange {
    Seconds,
    Rate,
    Ratio,
    Count,
    Attempts,
    PerYear,
}

/// 秒。0 以上 365 日以下。
///
/// ```
/// use slo_model::{OutOfRange, Rate, Seconds};
/// fn wait(_: Seconds) {}
/// wait(Seconds::try_new(0.5)?);
/// # Ok::<(), OutOfRange>(())
/// ```
///
/// `Rate` を渡すとコンパイルできない。
///
/// ```compile_fail,E0308
/// use slo_model::{OutOfRange, Rate, Seconds};
/// fn wait(_: Seconds) {}
/// wait(Rate::try_new(0.5)?);
/// # Ok::<(), OutOfRange>(())
/// ```
///
/// 検証を通さずに作ることもできない。
///
/// ```compile_fail,E0423
/// use slo_model::{OutOfRange, Rate, Seconds};
/// fn wait(_: Seconds) {}
/// wait(Seconds(0.5));
/// # Ok::<(), OutOfRange>(())
/// ```
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Seconds(f64);

impl Seconds {
    pub const MAX: Seconds = Seconds(31_536_000.0);

    pub fn try_new(value: f64) -> Result<Seconds, OutOfRange> {
        if (0.0..=Self::MAX.0).contains(&value) {
            Ok(Seconds(value))
        } else {
            Err(OutOfRange::Seconds)
        }
    }

    pub fn get(self) -> f64 {
        self.0
    }
}

/// 1 秒あたりの件数。0 より大きく 10,000 以下。
///
/// ```
/// use slo_model::{OutOfRange, Rate, Ratio};
/// fn arrive(_: Rate) {}
/// arrive(Rate::try_new(0.5)?);
/// # Ok::<(), OutOfRange>(())
/// ```
///
/// `Ratio` を渡すとコンパイルできない。
///
/// ```compile_fail,E0308
/// use slo_model::{OutOfRange, Rate, Ratio};
/// fn arrive(_: Rate) {}
/// arrive(Ratio::try_new(0.5)?);
/// # Ok::<(), OutOfRange>(())
/// ```
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rate(f64);

impl Rate {
    pub const MAX: Rate = Rate(10_000.0);

    pub fn try_new(value: f64) -> Result<Rate, OutOfRange> {
        if value > 0.0 && value <= Self::MAX.0 {
            Ok(Rate(value))
        } else {
            Err(OutOfRange::Rate)
        }
    }

    pub fn get(self) -> f64 {
        self.0
    }
}

/// 割合。0 以上 1 以下。
///
/// ```
/// use slo_model::{OutOfRange, Ratio, Seconds};
/// fn achieve(_: Ratio) {}
/// achieve(Ratio::try_new(0.5)?);
/// # Ok::<(), OutOfRange>(())
/// ```
///
/// `Seconds` を渡すとコンパイルできない。
///
/// ```compile_fail,E0308
/// use slo_model::{OutOfRange, Ratio, Seconds};
/// fn achieve(_: Ratio) {}
/// achieve(Seconds::try_new(0.5)?);
/// # Ok::<(), OutOfRange>(())
/// ```
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ratio(f64);

impl Ratio {
    pub fn try_new(value: f64) -> Result<Ratio, OutOfRange> {
        if (0.0..=1.0).contains(&value) {
            Ok(Ratio(value))
        } else {
            Err(OutOfRange::Ratio)
        }
    }

    pub fn get(self) -> f64 {
        self.0
    }
}

/// 個数。0 以上 1,000,000 以下。
///
/// ```
/// use slo_model::{Attempts, Count, OutOfRange};
/// fn start(_: Count) {}
/// start(Count::try_new(3)?);
/// # Ok::<(), OutOfRange>(())
/// ```
///
/// `Attempts` を渡すとコンパイルできない。
///
/// ```compile_fail,E0308
/// use slo_model::{Attempts, Count, OutOfRange};
/// fn start(_: Count) {}
/// start(Attempts::try_new(3)?);
/// # Ok::<(), OutOfRange>(())
/// ```
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Count(u32);

impl Count {
    pub const MAX: Count = Count(1_000_000);

    pub fn try_new(value: u32) -> Result<Count, OutOfRange> {
        if value <= Self::MAX.0 {
            Ok(Count(value))
        } else {
            Err(OutOfRange::Count)
        }
    }

    pub fn get(self) -> u32 {
        self.0
    }
}

/// 1 年あたりの回数。0 以上 1,000,000 以下。小数でもよい。0.5 は、2 年に 1 回である。
///
/// ```
/// use slo_model::{OutOfRange, PerYear, Rate};
/// fn fail(_: PerYear) {}
/// fail(PerYear::try_new(0.5)?);
/// # Ok::<(), OutOfRange>(())
/// ```
///
/// `Rate` を渡すとコンパイルできない。1 秒あたりの件数と、1 年あたりの回数は、取り違えやすい。
///
/// ```compile_fail,E0308
/// use slo_model::{OutOfRange, PerYear, Rate};
/// fn fail(_: PerYear) {}
/// fail(Rate::try_new(0.5)?);
/// # Ok::<(), OutOfRange>(())
/// ```
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PerYear(f64);

impl PerYear {
    pub const MAX: PerYear = PerYear(1_000_000.0);

    /// 1 年の秒数。365 日。
    pub const YEAR: Seconds = Seconds::MAX;

    pub fn try_new(value: f64) -> Result<PerYear, OutOfRange> {
        if (0.0..=Self::MAX.0).contains(&value) {
            Ok(PerYear(value))
        } else {
            Err(OutOfRange::PerYear)
        }
    }

    pub fn get(self) -> f64 {
        self.0
    }

    /// `window` のあいだに起きる見込みの回数。
    pub fn within(self, window: Seconds) -> f64 {
        self.0 * window.get() / Self::YEAR.get()
    }
}

/// 1 つの Item を届ける回数の上限。初回を含む。1 以上 10 以下。
///
/// ```
/// use slo_model::{Attempts, Count, OutOfRange};
/// fn deliver(_: Attempts) {}
/// deliver(Attempts::try_new(3)?);
/// # Ok::<(), OutOfRange>(())
/// ```
///
/// `Count` を渡すとコンパイルできない。
///
/// ```compile_fail,E0308
/// use slo_model::{Attempts, Count, OutOfRange};
/// fn deliver(_: Attempts) {}
/// deliver(Count::try_new(3)?);
/// # Ok::<(), OutOfRange>(())
/// ```
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Attempts(u32);

impl Attempts {
    pub const MAX: Attempts = Attempts(10);

    pub fn try_new(value: u32) -> Result<Attempts, OutOfRange> {
        if (1..=Self::MAX.0).contains(&value) {
            Ok(Attempts(value))
        } else {
            Err(OutOfRange::Attempts)
        }
    }

    pub fn get(self) -> u32 {
        self.0
    }
}

/// `u32` のどれかと等しい数だけを、その整数にする。小数、負の数、`u32` に収まらない数、NaN は `None`。
pub fn whole(number: f64) -> Option<u32> {
    // `f64` を `u32` に直す手段は `as` しかない。`number` 以下で最大の整数を、上の桁から決める。
    let floor = (0..u32::BITS).rev().fold(0, |floor, bit| {
        let next = floor + (1 << bit);
        if f64::from(next) <= number {
            next
        } else {
            floor
        }
    });
    (f64::from(floor) == number).then_some(floor)
}
