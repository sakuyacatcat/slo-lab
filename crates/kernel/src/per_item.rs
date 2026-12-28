use std::collections::BTreeMap;

use crate::action::ItemId;

/// この番号より小さい Item は、番号で直接引ける並びに持つ。
///
/// 検査器もシミュレーターも、Item の番号を 0 から詰めて振る。並びの長さは、書いた Item の番号の最大までである。
/// それより大きい番号は、木に持つ。離れた番号を 1 つ書いただけで、大きな並びを作らないためである。
/// 値は約 105 万で、受理される Item の数の上限 (100 万) より大きい。
const DENSE: u32 = 1 << 20;

/// Item ごとの値。書いていない Item の値は `T::default()` である。
///
/// 同じ中身は、いつも同じ形で持つ。並びの最後は既定の値にしない。木には既定の値を載せない。
/// そのため、derive した比較が、中身の比較になる。
#[derive(Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct PerItem<T> {
    dense: Vec<T>,
    sparse: BTreeMap<ItemId, T>,
}

impl<T: Copy + Default + PartialEq> PerItem<T> {
    pub(crate) fn get(&self, item: ItemId) -> T {
        let found = match dense_index(item) {
            Some(index) => self.dense.get(index),
            None => self.sparse.get(&item),
        };
        found.copied().unwrap_or_default()
    }

    /// `item` の値を書き換える。
    pub(crate) fn update(&mut self, item: ItemId, change: impl FnOnce(&mut T)) {
        let Some(index) = dense_index(item) else {
            let value = self.sparse.entry(item).or_default();
            change(value);
            if *value == T::default() {
                self.sparse.remove(&item);
            }
            return;
        };
        if self.dense.len() <= index {
            self.dense.resize(index + 1, T::default());
        }
        if let Some(value) = self.dense.get_mut(index) {
            change(value);
        }
        while self.dense.last() == Some(&T::default()) {
            self.dense.pop();
        }
    }

    /// 既定の値でない Item を、番号の小さい順に返す。
    pub(crate) fn iter(&self) -> impl Iterator<Item = (ItemId, T)> {
        let dense = (0..).map(ItemId).zip(self.dense.iter().copied());
        let sparse = self.sparse.iter().map(|(&item, &value)| (item, value));
        dense
            .chain(sparse)
            .filter(|&(_, value)| value != T::default())
    }
}

fn dense_index(item: ItemId) -> Option<usize> {
    (item.0 < DENSE)
        .then(|| usize::try_from(item.0).ok())
        .flatten()
}

#[cfg(test)]
mod per_item_update {
    use std::collections::BTreeMap;

    use crate::action::ItemId;
    use crate::per_item::{DENSE, PerItem};

    fn written(writes: &[(u32, u32)]) -> PerItem<u32> {
        let mut values = PerItem::default();
        for &(item, value) in writes {
            values.update(ItemId(item), |slot| *slot = value);
        }
        values
    }

    mod 書いていない_item_は既定の値を返す {
        use super::written;
        use crate::action::ItemId;
        use crate::per_item::DENSE;

        #[test]
        fn 境界値_並びと木の境目の前後の番号_なら_書いた番号だけがその値でほかは0() {
            let values = written(&[(DENSE - 1, 7), (DENSE, 8)]);
            for (item, expected) in [
                (0, 0),
                (DENSE - 2, 0),
                (DENSE - 1, 7),
                (DENSE, 8),
                (DENSE + 1, 0),
                (u32::MAX, 0),
            ] {
                assert_eq!(values.get(ItemId(item)), expected, "{item}");
            }
        }

        #[test]
        fn 同値分割_何も書いていない_なら_どの番号も0で並べるものがない() {
            let values = written(&[]);
            assert_eq!(values.get(ItemId(0)), 0);
            assert_eq!(values.iter().count(), 0);
        }
    }

    mod 既定の値でない_item_を番号の小さい順に並べる {
        use super::written;
        use crate::action::ItemId;
        use crate::per_item::DENSE;

        #[test]
        fn 同値分割_番号をばらばらの順に書く_なら_番号の順に書いた値だけを返す() {
            let values = written(&[(DENSE + 5, 1), (3, 2), (DENSE, 3), (0, 4), (7, 0)]);
            let listed: Vec<_> = values.iter().collect();
            assert_eq!(
                listed,
                [
                    (ItemId(0), 4),
                    (ItemId(3), 2),
                    (ItemId(DENSE), 3),
                    (ItemId(DENSE + 5), 1)
                ]
            );
        }
    }

    /// 検査器は、状態を比べて同じ状態を見分ける。書いた順や、既定の値に戻したことで、形が変わってはいけない。
    mod 同じ中身は書き方によらず等しい {
        use super::written;
        use crate::per_item::DENSE;

        #[test]
        fn デシジョンテーブル_書く順を変える_既定の値に戻す_既定の値を書く_なら_どれも等しい() {
            let plain = written(&[(1, 5), (DENSE, 6)]);
            for other in [
                written(&[(DENSE, 6), (1, 5)]),
                written(&[
                    (1, 5),
                    (9, 3),
                    (DENSE, 6),
                    (DENSE + 9, 3),
                    (9, 0),
                    (DENSE + 9, 0),
                ]),
                written(&[(4, 0), (1, 5), (DENSE + 4, 0), (DENSE, 6)]),
            ] {
                assert_eq!(other, plain);
                assert_eq!(other.cmp(&plain), std::cmp::Ordering::Equal);
            }
        }

        #[test]
        fn 同値分割_値が違う_なら_等しくない() {
            assert_ne!(written(&[(1, 5)]), written(&[(1, 6)]));
            assert_ne!(written(&[(1, 5)]), written(&[(2, 5)]));
            assert_ne!(written(&[(DENSE, 5)]), written(&[(DENSE + 1, 5)]));
        }
    }

    /// 速さのための持ち方である。答えには現れないので、形を直接確かめる。
    mod 番号の小さい_item_は並びに_大きい_item_は木に持つ {
        use super::written;
        use crate::per_item::DENSE;

        #[test]
        fn 境界値_境目の1つ手前と境目の番号_なら_並びと木に1つずつ入る() {
            let small = written(&[(3, 9)]);
            assert_eq!((small.dense.len(), small.sparse.len()), (4, 0));
            let last_dense = written(&[(DENSE - 1, 9)]);
            assert_eq!(last_dense.sparse.len(), 0);
            let first_sparse = written(&[(DENSE, 9)]);
            assert_eq!(
                (first_sparse.dense.len(), first_sparse.sparse.len()),
                (0, 1)
            );
        }

        #[test]
        fn 状態遷移_最後の_item_を既定の値に戻す_なら_並びが縮み木から消える() {
            let shrunk = written(&[(1, 5), (6, 7), (6, 0)]);
            assert_eq!(shrunk.dense.len(), 2);
            let emptied = written(&[(DENSE, 7), (DENSE, 0)]);
            assert_eq!(emptied.sparse.len(), 0);
        }
    }

    /// 木で持つ素朴な実装と、同じ答えを返す。
    mod 木で持つ実装と同じ値を返す {
        use super::{BTreeMap, DENSE, ItemId, PerItem};

        #[test]
        fn 同値分割_境目をまたぐ40個の番号に400回書く_なら_どの番号の値も並べた結果も一致する() {
            let mut values = PerItem::<u32>::default();
            let mut model = BTreeMap::new();
            // 線形合同法で、番号と値を決める。値は 0 から 3 で、0 は「消す」にあたる。
            let mut seed = 20_261_228_u32;
            for _ in 0..400 {
                seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                let item = DENSE - 20 + (seed >> 8) % 40;
                let value = (seed >> 24) % 4;
                values.update(ItemId(item), |slot| *slot = value);
                if value == 0 {
                    model.remove(&item);
                } else {
                    model.insert(item, value);
                }
                let listed: Vec<_> = values.iter().map(|(item, value)| (item.0, value)).collect();
                let expected: Vec<_> = model.iter().map(|(&item, &value)| (item, value)).collect();
                assert_eq!(listed, expected);
            }
            for item in DENSE - 21..DENSE + 21 {
                let expected = model.get(&item).copied().unwrap_or(0);
                assert_eq!(values.get(ItemId(item)), expected, "{item}");
            }
        }
    }
}
