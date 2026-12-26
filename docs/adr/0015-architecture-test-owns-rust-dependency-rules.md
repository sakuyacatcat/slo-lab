# ADR-0015: Rust の依存と lint の規則は、アーキテクチャテストが 1 か所で守る

- 状態: 採用。ADR-0003 の「守らせる仕組み」の Rust 側と、ADR-0006 の `bans` の `wrappers` と「新しい外部の crate を足すには `deny.toml` の変更が要る」を改める。テストでだけ使ってよい外部の crate の列は ADR-0023 で足した
- 日付: 2026-12-26

## 背景

ADR-0003 は、crate ごとに「依存してよい workspace 内の crate」と「依存してよい外部の crate」を表で決めた。守らせる仕組みは 3 つとしていた。Cargo、`cargo-deny` の `wrappers`、workspace 内の辺を調べるアーキテクチャテストである。

workspace を作って実際に壊してみると、次の 3 つは、どの検査も落とさなかった。

| 壊し方 | 落ちなかった理由 |
| --- | --- |
| `slo-kernel` に、一覧にない外部の crate `itoa` を足す | `wrappers` が制限するのは `deny.toml` に名前を書いた crate だけである。書いていない crate は素通りする |
| `slo-kernel` の `Cargo.toml` から `[lints] workspace = true` を消し、`unwrap()` を書く | lint の継承は crate ごとの任意の設定で、消しても何も落ちない |
| `crates/kernel/clippy.toml` を置き、`f64::ln` を書く | clippy は crate のディレクトリから親へ順に探し、最初に見つけた設定だけを読む。直下の禁止リストが隠れる |

「コアの crate は外部の crate を持たない」という ADR-0003 の表の約束は、守られていなかった。

## 決定

`crates/wasm/tests/architecture.rs` が、次の 4 つを確かめる。

1. workspace 内の依存が、表にあるものだけである。表にない辺と、行のない crate を落とす。
2. 外部の crate への依存が、表にあるものだけである。
3. すべての member の `Cargo.toml` が、workspace の lint を継承する。
4. clippy の設定が、workspace の直下の `clippy.toml` だけである。member のディレクトリから直下までのどこにも、`clippy.toml` と `.clippy.toml` を置かない。

表は許可の一覧であって、要求の一覧ではない。使うまで宣言しない。表にあってまだ使っていない依存は、crate の `Cargo.toml` にも、workspace の `[workspace.dependencies]` にも書かない。使い始める変更で足す。

表は 1 つだけ持つ。1 行が、crate の名前、workspace 内の依存先、外部の依存先を持つ。通常の依存、開発用の依存、ビルド用の依存を区別せずに数える。別名を付けた依存は、元の crate の名前で数える。

lint の継承は、`Cargo.toml` に `[lints]` と `workspace = true` の 2 行が続けて書かれていることで確かめる。同じ意味の別の書き方は落ちる。TOML を解釈する crate は足さない。

新しい外部の crate を足す手順は、この表に 1 行を書くことである。`deny.toml` の `wrappers` は使わない。同じ規則を 2 か所に書いて、手で同期させることになるからである。`cargo-deny` は、版の重複、ライセンス、取得元だけを調べる。

`rustfmt.toml` は作らない。必要な設定がない。edition は `Cargo.toml` から決まる。

## 理由

- 規則と、それを守る検査が 1 つの表に集まる。外部の crate を足す変更は、必ずその表の差分として見える。
- `cargo metadata` はすべての種類の依存を出す。開発用の依存に紛れ込ませる抜け道がない。
- lint の継承を文字列で調べると、判定できない書き方は不合格になる。安全な側に倒れる。
- 使う前の宣言は、固定した版の道具が警告にする。最初の版は表を要求の一覧にしていて、空の crate が使わない依存を宣言していた。Rust 1.101.0 の cargo は `unused dependency` を 8 件出した。crate から依存を外すと、今度は workspace 側の宣言に `unused workspace dependency` を 6 件出した。`cargo-deny` は、まだ使っていない crate への `wrappers` に `unused-wrapper` を 4 件出した。どれも検査は通るが、警告が常に出ている状態では、新しい警告に気づけない。

## 捨てた案

- `deny.toml` に、世の中のすべての crate を禁止として書く。書けない。
- `cargo-deny` の許可リスト (`allow`) を使う。推移的な依存もすべて列挙することになり、依存の更新のたびに書き換えが要る。
- TOML を解釈して lint の継承を調べる。`slo-wasm` に許した外部の crate は `serde`、`serde_json`、`wasm-bindgen`、`ts-rs` だけで、TOML の parser は入っていない。

## 影響

- 開発用の道具を足すときも、表の変更が要る。性質ベーステストの `proptest` をコアの crate に足す時点で、表に開発用の依存の扱いを決める必要がある。そのとき新しい ADR を書く。
- 塞いでいない抜け道が 2 つある。
  - 個別の項目に `#[allow(clippy::unwrap_used)]` と書けば、lint を止められる。レビューで見る。
  - `clippy.toml` の禁止リストは `f64` のメソッドだけを挙げている。`f32` は挙げていない。エンジンは `f32` を使わない設計である。

## 確認

固定した Rust 1.101.0 で確かめた。

- 実行して確認。何も壊していない状態で、整形、clippy、テスト、cargo-deny、canary の検査が通り、警告は 0 件である。使う前の宣言を残した版に戻すと、上の警告が手元でも出る。
- 実行して確認。表にある辺 (`slo-kernel` から `slo-model`) を足しても通る。表と逆向きの辺 (`slo-model` から `slo-kernel`) を足すと落ちる。
- 実行して確認。次の 7 通りに壊すと、テストが落ち、原因の crate かファイルの名前を出力した。

| 壊し方 | 出力 |
| --- | --- |
| `slo-kernel` に `itoa` を足す | `表にない外部の crate: ["slo-kernel -> itoa"]` |
| `slo-kernel` に `serde` を足す | `表にない外部の crate: ["slo-kernel -> serde"]` |
| `itoa` に別名を付け、開発用の依存として足す | 同じ |
| `slo-kernel` から `[lints]` を消す | ``Cargo.toml に `[lints]` と `workspace = true` の 2 行がない: ["slo-kernel"]`` |
| `crates/kernel/clippy.toml` を置く | `root の clippy.toml を隠す設定` と、そのファイルのパス |
| `crates/.clippy.toml` を置く | 同じ |
| `slo-kernel` から `slo-template` への依存を足す | `表にない: ["slo-kernel -> slo-template"]` |

- 実行して確認。壊す前は、最初の 3 つの壊し方で clippy、テスト、cargo-deny、canary の検査がすべて通っていた。
