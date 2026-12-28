//! 場面の障害のあとに残る構成が、長く続いたときにどうなるかを、待ち行列の式で答える (ADR-0052)。
//!
//! シミュレーターは、空の状態から 240 秒ほどを観測する。負荷が処理能力に近いと、その長さでは失敗が見えない。
//! ここでは、処理役の全部の枠が 1 本の待ち行列を分け合うモデル (M/M/c) の、定常の式を使う。
//! 式が「満たさない」と言えるときだけ答える。「満たす」とは言わない。

use slo_model::{Fault, Load, Redelivery, Scenario, ServiceTime, Spec, Workload};

use crate::capacity;
use crate::finding::Unsteady;

/// 待つ確率を数える、枠の数の上限。これより多い構成には、処理能力との比べ方だけを使う。
const MAX_SLOTS: u32 = 1_000_000;

/// 処理時間が固定の構成で、裾の比を数える項の数。
///
/// 項は、到着の件数が「枠の数 + 1」から 1 つずつ増えるときの確率である。山は「到着の平均 × e^`decay` − 枠の数」のあたりにあり、
/// 幅は、その平方根の数倍である。山がこの数より遠い構成では、裾そのものが倍精度で 0 になるので、比が違っていても答えは変わらない。
const TERMS: u32 = 50_000;

/// 場面の障害のあとに残る処理役と、その場面の負荷。止まった処理役は戻らない。
pub(crate) struct Queue {
    /// 1 秒に到着する件数。
    rate: f64,
    /// 1 秒に処理できる件数。
    capacity: f64,
    attempts: f64,
    /// client が待つ秒数。送信から数える timeout のときだけ。
    timeout: Option<f64>,
    /// 処理役の枠の数。`u32` に収まらなければ `None`。
    slots: Option<u32>,
    service: ServiceTime,
}

/// 定常の待ち時間の裾。負荷が処理能力より小さいときだけ決まる。
#[derive(Clone, Copy)]
enum Waiting {
    /// 処理時間が指数分布 (M/M/c)。裾は、式でちょうど決まる。
    Exponential {
        /// 1 つの枠が、1 秒に処理を終える件数。
        service: f64,
        /// 待ち行列が減る速さ。処理能力から負荷を引いた値。
        drain: f64,
        /// 到着した Item が、待たされる確率 (Erlang C)。
        waits: f64,
    },
    /// 処理時間が固定 (M/D/c)。裾を、下から押さえる (ADR-0061)。
    ///
    /// 処理時間 `step` ごとに見ると、系内の件数 N は、N' = max(N − 枠の数, 0) + その間の到着、と進む。
    /// 枠からあふれた件数 V = max(N − 枠の数, 0) が `v` 以上である確率は、`scale` × e^(−`decay` × `v`) 以上である。
    Fixed {
        /// 1 件の処理時間。
        step: f64,
        /// 枠の数。
        slots: f64,
        decay: f64,
        scale: f64,
    },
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
        let slots = pool
            .replicas()
            .get()
            .saturating_sub(crashed)
            .checked_mul(pool.concurrency().get());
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
            service: pool.service(),
        })
    }

    /// 定常の待ち。負荷が処理能力より小さいときに呼ぶ。式が使えない構成には `None`。
    fn waiting(&self) -> Option<Waiting> {
        let slots = self.slots.filter(|slots| (1..=MAX_SLOTS).contains(slots))?;
        match self.service {
            ServiceTime::Exponential { mean } => Waiting::exponential(
                slots,
                1.0 / mean.get(),
                self.capacity - self.rate,
                self.rate,
            ),
            ServiceTime::Fixed(step) => Some(Waiting::fixed(slots, step.get(), self.rate)),
        }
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
            // 失敗する割合を、下から押さえる。
            let share = if self.attempts <= 1.0 {
                // 再送がなければ、timeout までに終わらない Item が、そのまま失敗である。
                waiting.sojourn_beyond(timeout)
            } else {
                // 待ち行列で、timeout の送信回数ぶんより長く待たされる Item は、どの送信も timeout する。
                // 待ち時間は、1 秒に 1 秒より速くは減らないからである。再送は負荷を増やすだけなので、再送のない式の値で押さえられる。
                waiting.wait_beyond(self.attempts * timeout)
            };
            if share > ratio {
                Some(Unsteady::TimesOut { share })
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
    fn exponential(slots: u32, service: f64, drain: f64, rate: f64) -> Option<Waiting> {
        if !service.is_finite() {
            return None;
        }
        // Erlang B を、枠を 1 つずつ足して数える。桁あふれしない。
        let offered = rate / service;
        let blocked = (1..=slots).fold(1.0, |blocked, slot| {
            offered * blocked / (f64::from(slot) + offered * blocked)
        });
        let busy = offered / f64::from(slots);
        Some(Waiting::Exponential {
            service,
            drain,
            waits: blocked / (1.0 - busy * (1.0 - blocked)),
        })
    }

    /// 枠が `slots` 個、1 件の処理時間が `step` 秒、1 秒に `rate` 件が到着するときの、定常の待ちの下限。
    ///
    /// 枠からあふれた件数は、1 歩ごとに「その間の到着 − 枠の数」を足して、0 で止まる。到着は、平均 `rate` × `step` の Poisson 分布である。
    /// この形の待ち行列の裾には、指数関数の下限がある。`decay` は、1 歩の増分 U について E[e^(`decay` × U)] = 1 となる正の数。
    /// `scale` は、P(U ≥ 1) ÷ E[e^(`decay` × (U − 1)); U ≥ 1] で、Poisson 分布ではこれがいちばん小さい比である。
    fn fixed(slots: u32, step: f64, rate: f64) -> Waiting {
        let slots = f64::from(slots);
        let arrivals = rate * step;
        // a (e^θ − 1) = cθ の正の解を、2 分法で探す。θ = 0 の右では左辺が小さく、解で追い越す。
        // 解が 800 より大きければ、裾は倍精度で 0 になる。800 で止めてよい。
        let (_, decay) = (0..200).fold((0.0, 800.0), |(low, high), _| {
            let middle = (low + high) / 2.0;
            if arrivals * libm::expm1(middle) <= slots * middle {
                (middle, high)
            } else {
                (low, middle)
            }
        });
        // 解は 2 つの端のあいだにある。大きいほうを使うと、裾を小さく見積もる側に倒れる。
        // 到着が「枠の数 + 1 + k」件である確率を、k = 0 のときの確率で割った値と、それに e^(θk) を掛けた値を、k について足す。
        let growth = arrivals * libm::exp(decay);
        let (tail, moment, _, _) = (0..TERMS).fold(
            (0.0, 0.0, 1.0, 1.0),
            |(tail, moment, term, weighted), more| {
                let arrived = slots + 2.0 + f64::from(more);
                (
                    tail + term,
                    moment + weighted,
                    term * arrivals / arrived,
                    weighted * growth / arrived,
                )
            },
        );
        Waiting::Fixed {
            step,
            slots,
            decay,
            scale: tail / moment,
        }
    }

    /// 待ち行列で `seconds` より長く待つ確率。処理時間が固定なら、その下限。
    fn wait_beyond(self, seconds: f64) -> f64 {
        match self {
            Waiting::Exponential { drain, waits, .. } => waits * libm::exp(-drain * seconds),
            // 到着したときに系内が「枠の数 × (m + 2)」件以上なら、(m + 1) 歩は待つ。1 歩に出ていくのは、枠 1 つにつき、多くても 2 件までだからである。
            // m は、`seconds` を 1 件の処理時間で割って切り捨てた数。あふれた件数で言うと、枠の数 × (m + 1) 件以上である。
            Waiting::Fixed {
                step,
                slots,
                decay,
                scale,
            } => {
                // 割り算の丸めで、整数のすぐ下に落ちた商は、切り上げる。下限を、大きく見積もらない。
                let steps = libm::floor(seconds / step + 1e-9) + 1.0;
                scale * libm::exp(-decay * slots * steps)
            }
        }
    }

    /// 到着から処理が終わるまでが、`seconds` より長い確率。処理時間が固定なら、その下限。
    fn sojourn_beyond(self, seconds: f64) -> f64 {
        match self {
            Waiting::Exponential {
                service,
                drain,
                waits,
            } => {
                // 待つ Item は、待ち (速さ `drain` の指数分布) と処理 (速さ `service` の指数分布) の和だけかかる。
                // 速さが `slow` と `fast` の指数分布の和が `t` を超える確率は、
                // e^(−slow t) (1 + slow (1 − e^(−(fast − slow) t)) / (fast − slow)) である。
                // この形は、2 つの速さが近くても桁落ちせず、指数関数の引数が正にならない。
                let slow = drain.min(service);
                let gap = drain.max(service) - slow;
                let tail = if gap > 0.0 {
                    -libm::expm1(-gap * seconds) / gap
                } else {
                    seconds
                };
                let waited = libm::exp(-slow * seconds) * (1.0 + slow * tail);
                let served = libm::exp(-service * seconds);
                ((1.0 - waits) * served + waits * waited).clamp(0.0, 1.0)
            }
            // 処理だけで `seconds` を超えるなら、どの Item も終わらない。そうでなければ、処理時間を引いた残りより長く待つ確率である。
            Waiting::Fixed { step, .. } if seconds < step => 1.0,
            Waiting::Fixed { step, .. } => self.wait_beyond(seconds - step),
        }
    }
}
