# ADR-0006: Rust は rustfmt、clippy、cargo-deny で検査する

- 状態: 採用。clippy の呼び方は ADR-0014 で、外部の crate を足す手順は ADR-0015 で改めた。検査を呼ぶ入口は ADR-0016 で make にした。`deny.toml` の 2 つの例外は ADR-0019 にある
- 日付: 2026-12-25

## 背景

SLO Lab のエンジンは Rust の workspace で、7 つの crate からなる。6 つは副作用を持たないコア、1 つは Wasm と JSON を扱うシェルである。コアは panic してはいけない。Wasm の中の panic は、画面からは原因の分からない停止になる。

## 決定

### 道具

| 目的 | 道具 | CI での呼び方 |
| --- | --- | --- |
| 整形 | `rustfmt` | `cargo fmt --all --check` |
| lint | `clippy` | `cargo clippy --workspace --all-targets --locked -- -D warnings` |
| 依存の規則 | `cargo-deny` | `cargo deny check bans licenses sources` |

toolchain は安定版を `rust-toolchain.toml` で固定する。`rustfmt`、`clippy`、`wasm32-unknown-unknown` を同じファイルで指定する。

### lint の設定

共通の設定は workspace の `Cargo.toml` の `[workspace.lints]` に書く。各 crate は `[lints] workspace = true` で受け取る。

次の lint をエラーにする。

| lint | 止めるもの |
| --- | --- |
| `clippy::unwrap_used`、`clippy::expect_used` | 失敗を戻り値にせず落とすこと |
| `clippy::panic`、`clippy::todo`、`clippy::unimplemented`、`clippy::unreachable` | 明示的な panic |
| `clippy::indexing_slicing` | 範囲外で panic する添字アクセス |
| `clippy::as_conversions` | 桁あふれや切り捨てを黙って起こす `as` |
| `clippy::dbg_macro`、`clippy::print_stdout`、`clippy::print_stderr` | 消し忘れの出力 |
| `clippy::disallowed_methods`、`clippy::disallowed_types` | `clippy.toml` に書いた禁止リスト |

コアの 6 crate は `lib.rs` の先頭に `#![forbid(unsafe_code)]` を書く。シェルの `slo-wasm` は `wasm-bindgen` が生成するコードのために除く。

テストコードでは `unwrap_used`、`expect_used`、`panic`、`indexing_slicing` を許可する。テストは落ちることが仕事である。

`clippy.toml` の禁止リストは次のとおり。

- 型: `std::collections::HashMap`、`std::collections::HashSet`、`std::time::Instant`、`std::time::SystemTime`
- メソッド: `f64::ln`、`f64::exp`、`f64::powf` などの超越関数。代わりに `libm` を使う。`f64::sqrt` は IEEE 754 が結果を 1 つに定めるので許可する。

### 依存の規則

`deny.toml` に次を書く。

- `bans`。外部の crate ごとに、直接使ってよい crate を `wrappers` で指定する。同じ crate の複数の版を禁止する。
- `licenses`。許可するライセンスを列挙する。
- `sources`。crates.io 以外の取得元を禁止する。

脆弱性情報の照会 (`advisories`) はプルリクエストの必須チェックにしない。結果が照会した日によって変わるからである。定期実行に置く。

## 理由

- panic につながる書き方を lint で止めると、「コアは panic しない」がレビューではなく機械で守られる。
- `[workspace.lints]` に書くと、crate ごとに設定がずれない。
- `cargo-deny` は lockfile だけを見て合否を決める。同じ commit なら同じ結果になる。

## 捨てた案

- `clippy::pedantic` を丸ごと有効にする。好みの問題に近い指摘が多く、許可の注釈が増える。必要な lint を名前で選ぶ。
- `clippy::arithmetic_side_effects` を有効にする。あふれを止められるが、浮動小数点の計算が多いシミュレーションでは指摘が多すぎる。あふれは性質ベーステストで調べる。
- `cargo-audit` を使う。`cargo-deny` が同じ情報源を扱う。

## 影響

- 添字アクセスが書けないので、`get` と `Option` の処理が増える。
- 新しい外部の crate を足すには `deny.toml` の変更が要る。

## 確認

- 文書で確認。`cargo-deny` 0.22.3 の `bans.deny` は `wrappers` を受け付ける。`clippy` の禁止リストは組み込み型のメソッドを指定できる。
- 未確認。この環境に Rust の toolchain がなく、設定を 1 つも走らせていない。土台を作る段階で、lint ごとに違反を 1 つ書いて落ちることを確かめる。
