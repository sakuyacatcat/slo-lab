//! 場面の障害のあとに残る構成が、長く続いたときにどうなるかを、待ち行列の式で答える (ADR-0052)。
//!
//! シミュレーターは、空の状態から 240 秒ほどを観測する。負荷が処理能力に近いと、その長さでは失敗が見えない。
//! ここでは、処理役の全部の枠が 1 本の待ち行列を分け合うモデル (M/M/c) の、定常の式を使う。
//! 式が「満たさない」と言えるときだけ答える。「満たす」とは言わない。

use slo_model::{Fault, Load, Redelivery, Scenario, ServiceTime, Spec, Workload};

use crate::capacity;
use crate::finding::Unsteady;

/// 待つ確率を数える、枠の数の上限。これより多い構成には、処理能力との比べ方だけを使う。
const MAX_SLOTS: f64 = 1_000_000.0;

/// 場面の障害のあとに残る処理役と、その場面の負荷。止まった処理役は戻らない。
pub(crate) struct Queue {
    /// 1 秒に到着する件数。
    rate: f64,
    /// 1 秒に処理できる件数。
    capacity: f64,
    attempts: f64,
    /// client が待つ秒数。送信から数える timeout のときだけ。
    timeout: Option<f64>,
    /// 処理役の枠の数。
    slots: f64,
    /// 処理時間の平均の秒数。処理時間が指数分布のときだけ。
    mean: Option<f64>,
}

/// 定常の待ち時間の分布。処理時間が指数分布で、負荷が処理能力より小さいときだけ決まる。
#[derive(Clone, Copy)]
struct Waiting {
    /// 1 つの枠が、1 秒に処理を終える件数。
    service: f64,
    /// 待ち行列が減る速さ。処理能力から負荷を引いた値。
    drain: f64,
    /// 到着した Item が、待たされる確率 (Erlang C)。
    waits: f64,
}

impl Queue {
    /// 到着が続かない構成には `None`。
    pub(crate) fn after(spec: &Spec, scenario: &Scenario) -> Option<Queue> {
        let Workload::Open { normal, peak } = spec.workload() else {
            return None;
        };
        let rate = if scenario.load() == Load::Peak {
            peak
        } else {
            normal
        };
        let rate = rate.get();
        let pool = spec.stage().pool();
        let crashed = scenario
            .faults()
            .iter()
            .filter(|timed| timed.fault() == Fault::ProcessorCrash)
            .fold(0_u32, |crashed, _| crashed.saturating_add(1));
        let capacity = capacity::per_second(pool, crashed);
        let slots = f64::from(pool.replicas().get().saturating_sub(crashed))
            * f64::from(pool.concurrency().get());
        let delivery = spec.stage().delivery();
        Some(Queue {
            rate,
            capacity,
            attempts: f64::from(delivery.max_attempts().get()),
            timeout: match delivery.redelivery() {
                Redelivery::ClientRetry { timeout } => Some(timeout.get()),
                Redelivery::Visibility { .. } => None,
            },
            slots,
            mean: match pool.service() {
                ServiceTime::Exponential { mean } => Some(mean.get()),
                ServiceTime::Fixed(_) => None,
            },
        })
    }

    /// 定常の待ち。負荷が処理能力より小さいときに呼ぶ。式が使えない構成には `None`。
    fn waiting(&self) -> Option<Waiting> {
        Waiting::of(
            self.slots,
            1.0 / self.mean?,
            self.capacity - self.rate,
            self.rate,
        )
    }

    /// 負荷が処理能力以上なら、待ち行列は伸び続ける。処理時間の分布によらない。
    fn overloaded(&self) -> Option<Unsteady> {
        (self.rate >= self.capacity).then_some(Unsteady::Overloaded {
            rate: self.rate,
            capacity: self.capacity,
        })
    }

    /// 失敗してよい割合が `ratio`、期間が `window` 秒の Availability を、定常では満たせない理由。
    pub(crate) fn availability(&self, ratio: f64, window: f64) -> Option<Unsteady> {
        self.overloaded().or_else(|| {
            let timeout = self.timeout?;
            let waiting = self.waiting()?;
            if self.attempts <= 1.0 {
                // 再送がなければ、timeout までに終わらない Item が、そのまま失敗である。
                let share = waiting.sojourn_beyond(timeout);
                (share > ratio).then_some(Unsteady::TimesOut { share })
            } else if self.capacity - self.attempts * self.rate <= 0.0 {
                // 待ち時間が timeout を超えると、到着した Item がすべて再送され、負荷が処理能力以上になる。
                // そこからは、待ち行列が減らない。期間のあいだに 1 件でもそこまで待つ見込みなら、満たさない。
                let waits = self.rate * window * waiting.wait_beyond(timeout);
                (waits >= 1.0).then_some(Unsteady::Tips { waits })
            } else {
                None
            }
        })
    }

    /// `threshold` 秒以内に成功する割合が `objective` 以上、という Latency を、定常では満たせない理由。
    pub(crate) fn latency(&self, threshold: f64, objective: f64) -> Option<Unsteady> {
        self.overloaded().or_else(|| {
            let timeout = self.timeout?;
            let waiting = self.waiting()?;
            // 閾値以内に成功するには、最初の送信が閾値以内に終わるしかない。再送は timeout のあとに出るからである。
            // 再送がなければ、timeout より遅い閾値でも、timeout までに終わった分しか成功しない。
            // 再送は負荷を増やすだけなので、再送のない式の値は、割合の上限になる。
            let bound = (self.attempts <= 1.0 || threshold <= timeout)
                .then(|| 1.0 - waiting.sojourn_beyond(threshold.min(timeout)))?;
            (bound < objective).then_some(Unsteady::Slow { within: bound })
        })
    }
}

impl Waiting {
    /// 枠が `slots` 個、1 つの枠が 1 秒に `service` 件を終え、1 秒に `rate` 件が到着するときの、定常の待ち。
    /// `drain` は、処理能力から負荷を引いた値で、正である。
    fn of(slots: f64, service: f64, drain: f64, rate: f64) -> Option<Waiting> {
        if !(1.0..=MAX_SLOTS).contains(&slots) || !service.is_finite() {
            return None;
        }
        // Erlang B を、枠を 1 つずつ足して数える。桁あふれしない。
        let offered = rate / service;
        let mut blocked = 1.0;
        let mut slot = 0.0;
        while slot < slots {
            slot += 1.0;
            blocked = offered * blocked / (slot + offered * blocked);
        }
        let busy = offered / slots;
        Some(Waiting {
            service,
            drain,
            waits: blocked / (1.0 - busy * (1.0 - blocked)),
        })
    }

    /// 待ち行列で `seconds` より長く待つ確率。
    fn wait_beyond(self, seconds: f64) -> f64 {
        self.waits * libm::exp(-self.drain * seconds)
    }

    /// 到着から処理が終わるまでが、`seconds` より長い確率。
    fn sojourn_beyond(self, seconds: f64) -> f64 {
        // 待つ Item は、待ち (速さ `drain` の指数分布) と処理 (速さ `service` の指数分布) の和だけかかる。
        // 速さが `slow` と `fast` の指数分布の和が `t` を超える確率は、
        // e^(−slow t) (1 + slow (1 − e^(−(fast − slow) t)) / (fast − slow)) である。
        // この形は、2 つの速さが近くても桁落ちせず、指数関数の引数が正にならない。
        let slow = self.drain.min(self.service);
        let gap = self.drain.max(self.service) - slow;
        let tail = if gap > 0.0 {
            -libm::expm1(-gap * seconds) / gap
        } else {
            seconds
        };
        let waited = libm::exp(-slow * seconds) * (1.0 + slow * tail);
        let served = libm::exp(-self.service * seconds);
        ((1.0 - self.waits) * served + self.waits * waited).clamp(0.0, 1.0)
    }
}
