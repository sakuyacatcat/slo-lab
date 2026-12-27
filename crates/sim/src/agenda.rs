use std::collections::{BTreeMap, VecDeque};

/// 時刻のビット列と、予約した順。0 以上の `f64` は、ビット列の大小が値の大小と一致する。
type Key = (u64, u64);

/// これから起きること。早い順に、同じ時刻なら予約した順に取り出す。
pub(crate) struct Agenda<E, T> {
    now: f64,
    booked: u64,
    events: BTreeMap<Key, E>,
    /// timeout の長さは実行の途中で変わらないので、予約した順がそのまま起きる順になる。
    timeouts: VecDeque<(Key, T)>,
}

pub(crate) enum Next<E, T> {
    Event(E),
    Timeout(T),
}

impl<E, T> Agenda<E, T> {
    pub(crate) fn starting_at_zero() -> Agenda<E, T> {
        Agenda {
            now: 0.0,
            booked: 0,
            events: BTreeMap::new(),
            timeouts: VecDeque::new(),
        }
    }

    pub(crate) fn now(&self) -> f64 {
        self.now
    }

    pub(crate) fn after(&mut self, delay: f64, event: E) {
        let key = self.book(delay);
        self.events.insert(key, event);
    }

    /// `delay` には、いつも同じ長さを渡す。
    pub(crate) fn timeout_after(&mut self, delay: f64, timeout: T) {
        let key = self.book(delay);
        self.timeouts.push_back((key, timeout));
    }

    /// `until` より前に起きる次のことを取り出し、時刻をそこまで進める。
    pub(crate) fn pop_before(&mut self, until: f64) -> Option<Next<E, T>> {
        let event = self.events.first_key_value().map(|(&key, _)| key);
        let timeout = self.timeouts.front().map(|&(key, _)| key);
        let next = event.into_iter().chain(timeout).min()?;
        let at = f64::from_bits(next.0);
        if at >= until {
            return None;
        }
        self.now = at;
        if Some(next) == timeout {
            self.timeouts.pop_front().map(|(_, it)| Next::Timeout(it))
        } else {
            self.events.pop_first().map(|(_, it)| Next::Event(it))
        }
    }

    fn book(&mut self, delay: f64) -> Key {
        let at = self.now + delay;
        self.booked += 1;
        (at.to_bits(), self.booked)
    }
}
