# ADR-0003: 関数型コアと命令型シェルに分け、依存の向きをディレクトリで固定する

- 状態: 採用。Rust の canary の置き場所は ADR-0014 で、Rust 側の守らせる仕組みは ADR-0015 で、TypeScript 側の守らせる仕組みは ADR-0018 で改めた。`e2e` と Wasm の出力の扱いは ADR-0019 にある。テストでだけ使ってよい外部の crate の列は ADR-0023 で足した。`slo-wasm` のほか、コアの 5 つの crate (`slo-model`、`slo-template`、`slo-kernel`、`slo-check`、`slo-sim`) は `proptest` をテストでだけ使う。`slo-assess` の外部の依存に、`libm` を足した (ADR-0052)
- 日付: 2026-12-25

## 背景

SLO Lab のエンジンは、同じ入力から同じ出力を返さなければならない。時計、乱数、ファイル、DOM に触るコードが計算の中に混ざると、この性質は壊れる。

「計算のコードは副作用に触らない」という約束は、文章で書いても守られない。構造にして、破ったら lint が落ちるようにする。

## 決定

コードを 2 種類に分ける。

- コア。入力だけから出力が決まる関数。時計、乱数の種の取得、入出力、DOM に触らない。失敗は例外や panic ではなく戻り値で返す。
- シェル。外の世界と話す薄い層。入力を parse してコアに渡し、結果を外に出す。判断のロジックを持たない。

置き場所と、依存してよい相手を次のとおり固定する。

```
slo-lab/
├── Cargo.toml              workspace と共通の lint 設定
├── rust-toolchain.toml
├── clippy.toml  deny.toml  rustfmt.toml
├── crates/
│   ├── model/              コア。仕様の型、値の型、検証エラー
│   ├── template/           コア。利用者の言葉から仕様を作る
│   ├── kernel/             コア。状態遷移と、検証する性質
│   ├── check/              コア。網羅探索
│   ├── sim/                コア。離散イベントシミュレーション
│   ├── assess/             コア。結果から Finding を作る
│   └── wasm/               シェル。JSON、wasm-bindgen、型の出力
├── canary/rust/            workspace の外の crate。わざと lint を破り、落ちることを確かめる
├── fixtures/               入力と期待する出力の JSON。Rust と TypeScript の両方が読む
├── web/
│   ├── src/
│   │   ├── generated/      Rust から生成した型。手で書かない
│   │   ├── domain/         コア。Result、表示用の変換、入力途中の値
│   │   ├── engine/         シェル。Worker、Wasm の初期化、JSON の境界
│   │   ├── ui/             React の部品。props を受けて描くだけ
│   │   └── app/            シェル。状態、副作用、URL、組み立て
│   ├── e2e/                ビルド済みの成果物に対するテスト
│   └── canary/             わざと規則を破ったファイル。lint が落ちることを確かめる
├── docs/adr/
└── .github/
```

Rust の crate が依存してよい相手は次の表だけである。

| crate | 依存してよい workspace 内の crate | 依存してよい外部の crate |
| --- | --- | --- |
| `slo-model` | なし | なし |
| `slo-template` | `slo-model` | なし |
| `slo-kernel` | `slo-model` | なし |
| `slo-check` | `slo-model`、`slo-kernel` | なし |
| `slo-sim` | `slo-model`、`slo-kernel` | `libm` |
| `slo-assess` | `slo-model`、`slo-check`、`slo-sim` | なし |
| `slo-wasm` | すべて | `serde`、`serde_json`、`wasm-bindgen`、`ts-rs` |

`web/src` のディレクトリが import してよい相手は次の表だけである。

| ディレクトリ | import してよい相手 |
| --- | --- |
| `generated` | なし |
| `domain` | `generated` |
| `engine` | `domain`、`generated`、Wasm のパッケージ |
| `ui` | `domain`、`generated`、`react`、デザインシステム |
| `app` | すべて |

## 守らせる仕組み

Rust 側は 3 つで守る。

1. Cargo。crate は `Cargo.toml` に書いていない相手を import できない。循環も作れない。
2. `cargo-deny` の `bans`。外部の crate ごとに、それを直接使ってよい crate を `wrappers` で指定する。`serde` を `slo-kernel` に足すと落ちる。
3. アーキテクチャテスト。`cargo metadata` の出力から workspace 内の依存の辺を取り出し、上の表と一致することを確かめるテストを `crates/wasm/tests/architecture.rs` に置く。表にない辺を `Cargo.toml` に足すと落ちる。

TypeScript 側は 2 つで守る。

1. `dependency-cruiser`。上の表を `forbidden` の規則として書く。循環も禁止する。
2. ESLint。`src/domain` では `throw`、`new Date()`、`Date.now`、`Math.random` を禁止する。

## 理由

- crate を分けると、依存の向きはコンパイラが守る。1 つの crate の中の module では、向きを守らせる標準の lint がない。
- コアが外部の crate をほぼ持たないので、依存の更新で計算結果が変わる経路は `libm` だけになる。
- `ui` が `engine` を知らないので、部品は props だけで描ける。エンジンなしで画面を確かめられる。

## 捨てた案

- Rust を 1 crate にして module で分ける。設計の初版はこの形だった。依存の向きを lint で守るという要求が加わったので、crate に分けた。
- コアの crate を `no_std` にする。時計や入出力をコンパイラが拒否するので最も強い。しかし浮動小数点の `ln` などが使えず、得るものに比べて手間が大きい。`clippy` の禁止リストで同じ目的を果たす。
- TypeScript の依存の向きを ESLint の `no-restricted-imports` だけで守る。追加の道具が要らないが、循環を検出できない。

## 影響

- crate が 7 つになる。それぞれは小さい。
- 新しい依存の辺を足すには、`Cargo.toml` とアーキテクチャテストの表の 2 か所を直す。これは意図した手間である。

## 確認

- 実行して確認。`dependency-cruiser` 18.9.1 で、`domain` から `ui` への import と、`ui` から `engine` への import を 2 件とも検出した。違反のないファイルでは何も報告しなかった。
- 実行して確認。ESLint 10.17.0 で、`src/domain` の中の `throw`、`Math.random`、`Date.now` を検出した。
- 文書で確認。`cargo-deny` 0.22.3 の `bans.deny` は `wrappers` を受け付ける。
- 未確認。Rust 側の 3 つの仕組みは走らせていない。土台を作る段階で、表にない辺を足して落ちることを確かめる。
