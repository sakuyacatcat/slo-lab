use std::cmp::Ordering;
use std::collections::{BinaryHeap, VecDeque};

/// 時刻のビット列と、予約した順。0 以上の `f64` は、ビット列の大小が値の大小と一致する。
type Key = (u64, u64);

/// これから起きること。早い順に、同じ時刻なら予約した順に取り出す。
pub(crate) struct Agenda<E, T> {
    now: f64,
    booked: u64,
    /// 鍵の小さい順に取り出す。鍵は予約ごとに違うので、取り出す順は 1 通りに決まる。
    events: BinaryHeap<Booked<E>>,
    /// timeout の長さは実行の途中で変わらないので、予約した順がそのまま起きる順になる。
    timeouts: VecDeque<(Key, T)>,
}

/// 予約した出来事。鍵だけで比べる。`BinaryHeap` は大きい順に返すので、鍵の小さいほうを大きいとする。
struct Booked<E> {
    key: Key,
    event: E,
}

impl<E> Ord for Booked<E> {
    fn cmp(&self, other: &Booked<E>) -> Ordering {
        other.key.cmp(&self.key)
    }
}

impl<E> PartialOrd for Booked<E> {
    fn partial_cmp(&self, other: &Booked<E>) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl<E> PartialEq for Booked<E> {
    fn eq(&self, other: &Booked<E>) -> bool {
        self.key == other.key
    }
}

impl<E> Eq for Booked<E> {}

pub(crate) enum Next<E, T> {
    Event(E),
    Timeout(T),
}

impl<E, T> Agenda<E, T> {
    pub(crate) fn starting_at_zero() -> Agenda<E, T> {
        Agenda {
            now: 0.0,
            booked: 0,
            events: BinaryHeap::new(),
            timeouts: VecDeque::new(),
        }
    }

    pub(crate) fn now(&self) -> f64 {
        self.now
    }

    pub(crate) fn after(&mut self, delay: f64, event: E) {
        let key = self.book(delay);
        self.events.push(Booked { key, event });
    }

    /// `delay` には、いつも同じ長さを渡す。
    pub(crate) fn timeout_after(&mut self, delay: f64, timeout: T) {
        let key = self.book(delay);
        self.timeouts.push_back((key, timeout));
    }

    /// `until` より前に起きる次のことを取り出し、時刻をそこまで進める。
    pub(crate) fn pop_before(&mut self, until: f64) -> Option<Next<E, T>> {
        let event = self.events.peek().map(|booked| booked.key);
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
            self.events.pop().map(|booked| Next::Event(booked.event))
        }
    }

    fn book(&mut self, delay: f64) -> Key {
        let at = self.now + delay;
        self.booked += 1;
        (at.to_bits(), self.booked)
    }
}

/// `BinaryHeap` は `cmp` だけを呼ぶので、`eq` は crate の外から確かめられない。
#[cfg(test)]
mod booked_eq {
    mod 鍵だけで比べ鍵の小さいほうを大きいとする {
        use std::cmp::Ordering;

        use crate::agenda::Booked;

        fn booked(key: (u64, u64), event: u8) -> Booked<u8> {
            Booked { key, event }
        }

        #[test]
        fn デシジョンテーブル_同じ鍵で中身が違う_鍵が違い中身が同じ_なら_等しいと等しくない() {
            assert!(booked((1, 2), 7) == booked((1, 2), 8));
            assert!(booked((1, 2), 7) != booked((1, 3), 7));
        }

        #[test]
        fn 境界値_時刻が同じで予約が先_時刻が早くて予約があと_なら_どちらも大きい() {
            assert_eq!(booked((5, 1), 0).cmp(&booked((5, 2), 0)), Ordering::Greater);
            assert_eq!(booked((4, 9), 0).cmp(&booked((5, 1), 0)), Ordering::Greater);
            assert_eq!(
                booked((5, 1), 0).partial_cmp(&booked((5, 1), 1)),
                Some(Ordering::Equal)
            );
        }
    }
}

#[cfg(test)]
mod agenda_pop_before {
    mod 早い順に同じ時刻なら予約した順に取り出す {
        use crate::agenda::{Agenda, Next};

        /// 取り出した順に、出来事は正の数、timeout は負の数で並べる。
        fn drained(agenda: &mut Agenda<i32, i32>, until: f64) -> Vec<i32> {
            let mut popped = Vec::new();
            while let Some(next) = agenda.pop_before(until) {
                popped.push(match next {
                    Next::Event(event) => event,
                    Next::Timeout(timeout) => -timeout,
                });
            }
            popped
        }

        /// ヒープは、鍵が同じものを入れた順には返さない。予約した順を鍵に入れているので、順が決まる。
        #[test]
        fn 同値分割_同じ時刻に9つの出来事を予約する_なら_予約した順に取り出す() {
            let mut agenda = Agenda::starting_at_zero();
            for event in 1..=9 {
                agenda.after(2.0, event);
            }
            assert_eq!(drained(&mut agenda, 3.0), [1, 2, 3, 4, 5, 6, 7, 8, 9]);
        }

        #[test]
        fn 同値分割_遅い順に予約する_なら_早い順に取り出す() {
            let mut agenda = Agenda::starting_at_zero();
            for (delay, event) in [(3.0, 1), (1.0, 2), (2.0, 3)] {
                agenda.after(delay, event);
            }
            assert_eq!(drained(&mut agenda, 4.0), [2, 3, 1]);
            assert!((agenda.now() - 3.0).abs() < f64::EPSILON);
        }

        #[test]
        fn デシジョンテーブル_同じ時刻の出来事と_timeout_を交互に予約する_なら_予約した順に取り出す()
         {
            let mut agenda = Agenda::starting_at_zero();
            agenda.after(2.0, 1);
            agenda.timeout_after(2.0, 2);
            agenda.after(2.0, 3);
            agenda.timeout_after(2.0, 4);
            assert_eq!(drained(&mut agenda, 3.0), [1, -2, 3, -4]);
        }

        #[test]
        fn 境界値_ちょうど_until_の時刻の出来事_なら_取り出さずに残す() {
            let mut agenda = Agenda::starting_at_zero();
            agenda.after(1.0, 1);
            agenda.after(2.0, 2);
            assert_eq!(drained(&mut agenda, 2.0), [1]);
            assert_eq!(drained(&mut agenda, 2.5), [2]);
        }
    }
}
