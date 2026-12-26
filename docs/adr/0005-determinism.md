# ADR-0005: 同じ入力から同じ出力を得ることを、コードと CI の両方で守る

- 状態: 採用。pnpm と `packageManager` による固定は、ADR-0017 で npm と `.node-version` に改めた
- 日付: 2026-12-25

## 背景

SLO Lab は 2 つの意味で「同じ結果」を必要とする。

- エンジン。同じ仕様と同じ seed からは、どの機械でも、何年後でも、同じ結果が出る。共有した URL を開いた人が別の数字を見てはいけない。
- CI。同じ commit に対しては、何度走らせても同じ合否が出る。そうでなければ、合否を根拠に依存の更新をマージできない。

## 決定

### エンジン

- 乱数生成器は自分で実装し、`slo-sim` に置く。外部の乱数 crate を使わない。seed は入力として受け取る。
- 指数関数、対数などの数学関数は `libm` crate を通して呼ぶ。標準ライブラリの `f64::ln` などは使わない。
- 時計を読まない。`std::time::Instant` と `std::time::SystemTime` を禁止する。
- 走査の順序が決まらない `HashMap` と `HashSet` を禁止する。`BTreeMap` と `BTreeSet` を使う。
- 上の 3 つの禁止は `clippy.toml` の `disallowed-methods` と `disallowed-types` に書く。

### 性質ベーステスト

- プルリクエストの CI では seed を固定する。Rust は `proptest` の `Config::rng_seed`、TypeScript は `fc.configureGlobal({ seed })` を使う。
- 週 1 回の定期実行では seed を固定せず、試行回数を増やす。失敗したら、その入力を名前付きの例示テストとして足す。

### CI の必須チェック

- プルリクエストの合否は、リポジトリの中身だけで決まるチェックで判定する。
- 時刻や外部のデータベースに依存するチェックは必須にしない。脆弱性情報の照会がこれにあたる。定期実行に置き、見つけたら issue にする。
- lockfile を commit する。CI は `cargo --locked` と `pnpm install --frozen-lockfile` で動かす。
- toolchain の版は `rust-toolchain.toml` と `package.json` の `packageManager`、`.node-version` で固定する。

## 理由

- 外部の乱数 crate は、版が上がると同じ seed から別の列を返すことがある。自分で持てば、列は変わらない。必要な実装は数十行である。
- 標準ライブラリの数学関数は、ネイティブでは OS のライブラリ、Wasm では別の実装を呼ぶ。最後の桁が食い違う余地がある。`libm` は純粋な Rust の実装で、どの対象でも同じコードが動く。
- プルリクエストで seed を固定しないと、コードが変わっていないのに CI が落ちる日が出る。探索は定期実行に任せる。

## 捨てた案

- `rand` と `rand_chacha` を使う。実績はあるが、値の安定性を版をまたいで保証していない分布がある。
- 性質ベーステストを常に無作為な seed で回す。見つかる不具合は増えるが、合否が commit だけで決まらなくなる。

## 影響

- 乱数生成器と分布の実装を自分で保守する。既知の出力列と照合するテストを置く。
- ネイティブと Wasm で結果が 1 ビットでも違えば CI が落ちる。`fixtures/` の同じ入力を両方に通して比べる。

## 確認

- 実行して確認。`fast-check` 5.0.1 で seed を固定すると、2 回の実行がどちらも `seed=20261225` を報告した。環境変数で別の seed に切り替えられた。
- 文書で確認。`proptest` 1.12.0 の `Config` は `rng_seed` と `failure_persistence` を持つ。
- 文書で確認。`clippy` の `disallowed-methods` は `"f32::clamp"` のような組み込み型のメソッドを指定できる。
- 未確認。ネイティブと Wasm で結果が一致することは走らせていない。土台を作る段階で、乱数と対数を使う最小の関数について一致を確かめる。
