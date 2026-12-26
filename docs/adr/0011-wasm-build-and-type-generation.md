# ADR-0011: Wasm は wasm-pack でビルドし、型は ts-rs で生成し、UI は Vite と pnpm で組む

- 状態: 採用。web のパッケージ管理は ADR-0017 で npm に改めた。版、wasm-pack の引数、型の生成と差分検査の手順は ADR-0019 で改めた
- 日付: 2026-12-25

## 背景

SLO Lab のエンジンは Rust で書き、ブラウザでは Wasm として動かす。UI は React と TypeScript で書く。境界を渡るのは JSON の文字列である。GitHub Pages に静的ファイルとして置く。

Rust と TypeScript をつなぐ道具は 3 つ要る。Wasm を作る道具、TypeScript の型を作る道具、UI を束ねる道具である。

## 決定

| 目的 | 道具 | 2026-12-25 時点の版 |
| --- | --- | --- |
| Rust と JavaScript の橋渡し | `wasm-bindgen` | 0.2.131 |
| Wasm のビルド | `wasm-pack build --target web` | 0.15.2 |
| TypeScript の型の生成 | `ts-rs` | 12.0.1 |
| UI のビルドと開発サーバー | Vite | 8.4.6 |
| UI の枠組み | React | 19.3.1 |
| 単体テスト | Vitest | 5.1.2 |
| 性質ベーステスト | `proptest`、`fast-check` と `@fast-check/vitest` | 1.12.0、5.0.1 と 0.6.2 |
| end-to-end | Playwright と `@axe-core/playwright` | 1.66.1 と 4.14.1 |
| 変異テスト | `cargo-mutants`、StrykerJS | 27.1.0、10.2.0 |
| パッケージ管理 | pnpm | 12 系 |

### Wasm の公開面

`crates/wasm` が公開する関数は、JSON の文字列を受け取り JSON の文字列を返すものだけにする。`wasm-bindgen` の属性はこの crate にだけ書く。

同じ関数を、`wasm-bindgen` を通さずに Rust のテストから呼べるようにする。正解データの検査をネイティブでも走らせるためである。

### 型の生成

境界を渡る型は `crates/wasm` に置き、`ts-rs` の derive を付ける。`cargo test` が `web/src/generated/` に型を書き出す。生成したファイルは commit する。CI は再生成して `git diff --exit-code` で差分を調べる。

### UI からの読み込み

`wasm-pack` の出力は ES module で、Vite がそのまま扱う。追加の Vite プラグインは使わない。Vitest からは、Wasm のバイト列をファイルから読んで初期化する。

## 理由

- `wasm-pack` は、`Cargo.lock` にある `wasm-bindgen` の版に合う CLI を自分で用意する。`wasm-bindgen` の crate と CLI は版が一致しないと動かない。Dependabot が crate の版を上げたとき、CLI の版を別に上げる作業が要らない。
- `ts-rs` は `wasm-bindgen` に依存しない。境界が JSON の文字列なので、型の生成と Wasm の橋渡しを切り離せる。
- 生成した型を commit すると、Rust の環境がなくても TypeScript の型検査が走る。型の変更が差分として見える。

## 捨てた案

- `wasm-bindgen-cli` を直接使う。道具は 1 つ減るが、crate と CLI の版を自分で合わせ続けることになる。
- `tsify`。`wasm-bindgen` と組み合わせて構造体を直接渡す方式に向く。この設計は構造体を直接渡さない。
- `specta`。branded type の例を持つが、2.0 はまだリリース候補である。
- `wasm-bindgen` を使わず、メモリの受け渡しを自分で書く。依存はなくなるが、`unsafe` なコードを自分で保守することになる。

## 影響

- CI は Rust の toolchain と `wasm-pack` を入れる。`wasm-pack` の版は workflow に書いて固定する。
- 型を変えたら、生成したファイルも一緒に commit する。忘れると CI が落ちる。

## 確認

- 文書で確認。上の版は crates.io と npm のレジストリで調べた。`wasm-pack` と `wasm-bindgen` のリポジトリは 2026 年 12 月に更新があり、アーカイブされていない。
- 文書で確認。`ts-rs` は `cargo test` で型を書き出し、`#[ts(type = "..")]` で出力する型を上書きできる。
- 実行して確認。Vitest 5.1.2 は TypeScript 6.0.3 のもとで動いた。
- 未確認。`wasm-pack` のビルド、Vite からの読み込み、Vitest からの初期化は走らせていない。Rust の toolchain がなかった。土台を作る段階で、文字列をそのまま返す関数 1 つを Vitest とブラウザの両方から呼んで確かめる。
