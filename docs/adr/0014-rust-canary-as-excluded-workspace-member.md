# ADR-0014: Rust の canary は workspace の member にし、既定の対象から外す

- 状態: 採用。ADR-0003 と ADR-0008 の「workspace の外の crate」という記述と、ADR-0006 の clippy の呼び方を改める。検査を呼ぶ入口は ADR-0016 で make にした
- 日付: 2026-12-26

## 背景

canary は、わざと lint の規則を破ったコードである。CI は、道具が期待した規則の名前を報告することを確かめる。設定の変更や道具の更新で規則が黙って外れたとき、これが落ちる。

ADR-0003 と ADR-0008 は、Rust の canary を「workspace の外の crate」に置くとしていた。しかし lint の設定は workspace の `Cargo.toml` の `[workspace.lints]` にある。workspace の外の crate はこれを継承できない。外に置くと、canary のために同じ設定を複製することになり、本物の設定が効いているかを確かめられない。

## 決定

- canary の crate `slo-canary` を `canary/rust/` に置き、workspace の member にする。`[lints] workspace = true` で本物の設定を継承する。
- workspace の `default-members` を `crates/*` だけにする。`slo-canary` は既定の対象に入らない。
- 通常の検査は、`--workspace` を付けずに呼ぶ。対象は `default-members` になる。
  - `cargo clippy --all-targets --locked -- -D warnings`
  - `cargo test --locked`
- canary の検査は `slo-canary` だけを対象に clippy を呼び、報告された lint の名前の集合を、期待する一覧と比べる。一致しなければ落とす。
- アーキテクチャテストの表は、`slo-canary` を「依存なし」の行として持つ。

## 理由

canary が本物の設定を継承するので、設定から lint を 1 つ消すと canary の検査が落ちる。複製した設定では、この落ち方をしない。

## 捨てた案

- workspace の外に置き、設定を複製する。本物の設定の変更を検出できない。
- 本体の crate の中に feature で切り替える module として置く。本体のコードに、わざと破ったコードが混ざる。

## 影響

- `--workspace` を付けて clippy を呼ぶと、canary の違反で落ちる。CI と手元の手順は `--workspace` を付けない形にそろえる。
- `cargo fmt --all --check` は canary も対象にする。canary も整形しておく。

## 確認

- 未確認。この判断は設計の段階のもので、まだ走らせていない。P1 で、`[workspace.lints]` から lint を 1 つ外すと canary の検査が落ちることを確かめる。
