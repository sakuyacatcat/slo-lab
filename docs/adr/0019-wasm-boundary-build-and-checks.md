# ADR-0019: Wasm の境界は wasm-pack で作り、型の生成、境界のテスト、画面のテストで守る

- 状態: 採用。ADR-0011 の版と型の生成の手順、ADR-0006 の「同じ crate の複数の版を禁止」、ADR-0016 の領域の一覧を改める。「塞いでいない点」のうち、64 ビットの整数の渡し方は ADR-0022 で決めた。`Spec` を検証する入口 `parse_spec` と `fixtures/spec` は ADR-0023 で足した。Vite の base は ADR-0033 で `./` にした。画面は `echo` を呼ばなくなり、画面のテストは本物の画面を操作するものに置き換えた (ADR-0032)。`echo` は ADR-0039 で消した
- 日付: 2026-12-26

## 背景

SLO Lab のエンジンは Rust で書き、ブラウザでは Wasm として Web Worker の中で動かす。境界を渡るのは JSON の文字列である (ADR-0002)。Rust の型から TypeScript の型を生成する (ADR-0004、ADR-0011)。

エンジンの中身を書く前に、この経路を端から端まで通し、Rust と TypeScript がずれたら検査が落ちる状態を作る。経路の確認のために、受け取った JSON を parse して同じ内容を返す `echo` を 1 つだけ置く。`echo` は、本物の公開関数が入る段階で消す。

ADR-0011 は Wasm のビルドに wasm-pack を選んでいた。実際に動かして、選び直すかを検討した。

## 決定

### Wasm のビルドは wasm-pack のままにする

- `wasm-pack build crates/wasm --target web --no-opt --no-pack` で `web/wasm/` に出力する。`web/wasm/` は git に入れない。
- `--no-opt` で `wasm-opt` を使わない。入っている機械と入っていない機械で、出力が変わらないようにする。
- `--no-pack` で `package.json` を作らない。使わないからである。
- `wasm-bindgen` は `=0.2.130` と、版を完全に固定する。対応する CLI は wasm-pack が用意する。置き場所は `WASM_PACK_CACHE` で、`Makefile` がプロジェクトの `.wasm-pack-cache/` に向ける。
- 出力は `Makefile` のファイルの target である。Rust のソースが変わったときだけ作り直す。型検査、lint、依存の検査、テストは、この出力を必要とする。
- CI は `.wasm-pack-cache/` を `actions/cache` で使い回す。鍵は、OS、wasm-pack の版、`wasm-bindgen` の版を書いた `crates/wasm/Cargo.toml` である。cache が当たらないときも結果は同じで、遅くなるだけである。

### 型の生成

- 境界を渡る型は `crates/wasm` に置き、`ts-rs` の derive を付ける。newtype は `#[ts(type = "...")]` で branded type として出す。
- 生成は `cargo run --example generate-types` で行う。`cargo test` の副作用としては書き出さない。
- 生成したファイルは `web/src/generated/` に commit する。
- `make web-gen` は、型を `target/generated-types` に作り直して Prettier をかけ、`web/src/generated` と `diff -r` で比べる。違えば落とす。古いファイルが残っている場合も、手で足したファイルがある場合も落ちる。
- `make web-gen-write` は `web/src/generated` を書き直す。これは検査ではない。

### 境界の規則

- 検証は Rust が 1 回だけ行う。不正な JSON も、形の違う JSON も、`{"kind":"err",...}` の形で返す。panic しない。
- 応答の形は `web/src/domain/result.ts` の `Result` と同じにする。
- branded type は応答の中にだけ現れる。要求の型は素の `number` である。画面の側は brand を作らない。
- TypeScript で `JSON.parse` の結果を型に読み替えるのは `web/src/engine/parse.ts` だけである。ESLint の設定でこのファイルを名指しして、型アサーションの禁止を外す。外れるのは `JSON.parse` の結果に付ける場合だけである。
- Worker とのやり取りは `MessageEvent<string>` だけにする。型付きの値を直接渡さない。

### テスト

| 層 | 確かめること | 場所 |
| --- | --- | --- |
| ネイティブ | `fixtures/echo/` の全入力に対する出力が、期待とバイト列で一致する | `crates/wasm/tests/echo.rs` |
| 境界 | 同じ fixtures を本物の Wasm に通して、同じバイト列になる | `web/src/engine/echo.test.ts` |
| 画面 | ビルドしたページを開くと、Worker の中の Wasm が返した文字列が表示される | `web/e2e/echo.test.ts` |

画面のテストは新しい領域 `e2e` である。`make e2e` は Vite でビルドし、`vite preview` に対して Playwright を走らせる。`make check` は `rust`、`web`、`e2e` を走らせる。CI の job も 3 つになり、どれも検査の step は `make --keep-going <領域>` の 1 つである。

Chromium に足す引数は、環境変数 `E2E_CHROMIUM_ARGS` から読む。既定では何も足さない。

### 版の選び方

`wasm-bindgen` は 0.2.131 ではなく 0.2.130 を、Vite は 8.4.6 ではなく 8.4.5 を使う。新しいほうは、選んだ時点で公開から 1 日だった。npm は `min-release-age` で止めるが、cargo には同じ仕組みがない。crate の版は、足すときに公開日を確かめる。

### `deny.toml` の例外

`serde`、`wasm-bindgen`、`ts-rs` を入れると、`cargo-deny` の 2 つの検査が落ちた。例外を 2 つだけ足す。

- `syn` の 2 系を、版の重複の検査から外す。`ts-rs-macros` 12.0.1 だけが使う。
- `unicode-ident` に、ライセンス `Unicode-3.0` を許す。

## 理由

- wasm-pack は、Rust を Wasm にする手順の標準である。`wasm-bindgen` の版が上がると、対応する CLI を自分で用意する。Dependabot の更新が、人手なしで CI を通る。
- 型を別のディレクトリに作り直して比べると、commit する前でも検査できる。生成の副作用が作業ツリーに残らない。
- fixtures を Rust と TypeScript の両方が読むと、境界の形のずれと、ネイティブと Wasm の挙動のずれを、同じファイルで検出できる。

## 捨てた案

- wasm-pack をやめ、`cargo build` と `wasm-bindgen` の CLI を直接呼ぶ。CLI は版と checksum を固定して取得する。取得するものがすべて書かれる利点がある。しかし `wasm-bindgen` の版が上がるたびに checksum を手で書き換えることになり、Dependabot の更新が CI を通らなくなる。
- `wasm-bindgen` の CLI を、開発機の環境管理で入れる。crate の版と開発機の版を、手で合わせ続けることになる。
- 型の生成を `#[ts(export)]` に任せる。`cargo test` のたびにファイルが書き出される。

## 影響

- CI の `web` と `e2e` の job は、Rust の toolchain と wasm-pack を必要とする。wasm-pack は 0.15.2 の release の tarball を、SHA-256 を照合して入れる。同じ手順が 2 つの job に重複している。
- wasm-pack は、Linux でも macOS でも、`wasm-bindgen` の CLI を出来合いで取得しない。ソースからコンパイルする。cache が当たらない実行では、`web` と `e2e` の job がそれぞれ約 4 分かかる。job の上限の 5 分に近い。`wasm-bindgen` の版を上げた直後の 1 回がこれにあたる。
- その CLI の依存には、取り下げ済みの crate が 4 つと、将来の Rust で拒否されるコードを含む crate が 2 つある。コンパイルのときに警告が出る。上流の問題で、こちらでは直せない。
- 開発機の wasm-pack は 0.15.0 で、CI は 0.15.2 である。開発機では、ビルドのたびに「新しい版がある」という警告が出る。
- 開発に使っている sandbox では、次の 3 つが要る。
  - wasm-pack が CLI を用意する最初の 1 回は、sandbox の外で実行する。`wasm-bindgen` の版が上がるたびに 1 回である。
  - localhost での待ち受けを sandbox の設定で許可する。
  - Chromium は `E2E_CHROMIUM_ARGS=--single-process` で起動する。素のままでは、子プロセスの間の通信の登録を sandbox が拒否する。
- 塞いでいない点がある。
  - `ts-rs` は `u64` と `i64` を `bigint` として出す。`JSON.parse` は `number` を返すので、生成される型が実際と食い違う。64 ビットの整数を境界に通す前に、渡し方を決める。
  - brand の中身の `number` は、`#[ts(type)]` に手で書いている。Rust の内側の型と結び付けるものは fixtures だけである。
  - 書き出す型の根は、`generate-types.rs` に手で並べている。並べ忘れた型は生成されない。
  - `app` は Wasm を直接 import できる。ADR-0003 が `app` に制限を置いていないからである。
  - `e2e` のテストの題名は lint していない。3 層の形は手で守っている。
  - JSON への書き出しが失敗すると、Rust は空の文字列を返す。TypeScript の `JSON.parse` が例外を出し、呼び出しは失敗する。今の型では書き出しは失敗しない。
  - Worker が応答を返さず、エラーも出さない場合、呼び出しは終わらない。
  - Vite は base を `/` としてビルドする。GitHub Pages に置くときは base の指定が要る見込みである。
  - make は更新時刻を 1 秒の単位で比べる。同じ 1 秒の中でソースを 2 回変えると、Wasm を作り直さないことがある。CI は毎回最初から作るので影響しない。

## 確認

Rust 1.101.0、Node 26.13.1、wasm-pack 0.15.0、Playwright 1.66.1 で確かめた。

- 実行して確認。wasm-pack 0.15.0 は、出来合いの CLI を取得せず、`cargo install` で `wasm-bindgen-cli` 0.2.130 をソースからコンパイルした。sandbox の外で 17 秒かかった。sandbox の中では、依存の展開が止められて失敗した。CLI が `.wasm-pack-cache/` に入ったあとは、sandbox の中で 0.5 秒で作り直せた。
- 実行して確認。`ts-rs` 12.0.1 は、newtype を `number & { readonly __brand: "EchoCount" }` として出した。素の `number` をその型に代入すると、型検査が `TS2322` で止めた。
- 実行して確認。Vite 8.4.5 と Vitest 5.1.2 は、wasm-pack の出力をプラグインなしで読んだ。
- 実行して確認。`make check` は通り、検査からの警告はない。Rust の canary は 41 件、web の canary は 66 件、Vitest は 9 件、Playwright は 1 件である。
- 実行して確認。Wasm は 124,207 バイトで、gzip 後は 52,149 バイトである。上限は 100 kB である。
- 実行して確認。次の 9 通りに壊し、どれも対応する検査が落ちた。

| 壊し方 | 落ちた検査 |
| --- | --- |
| Rust の境界の型に field を足し、型を作り直さない | `web-gen` |
| `web/src/generated` に手で書いたファイルを置く | `web-gen` |
| `echo` の出力を変える | `rust-test` と `web-test` の両方 |
| Worker が別の文字列を返す | `e2e-test`。期待と実際の文字列を並べて出した |
| `ui` から Wasm を import する | `web-arch` |
| `engine/client.ts` に型アサーションを書く | `web-lint` |
| `parse.ts` で、`JSON.parse` の結果ではないものに型アサーションを書く | `web-lint` |
| fixture の `output.json` を 1 つ消す | `rust-test` と `web-test` の両方 |
| 素の `number` を `EchoCount` に代入する | `web-typecheck` |

- 実行して確認。sandbox の中の Chromium は、素のままでは `bootstrap_check_in ... Permission denied` で終了した。`--single-process` を付けると起動し、ページ、Worker、Wasm の往復が通った。
- 文書で確認。CI に書いた wasm-pack 0.15.2 の SHA-256 は、GitHub の release の記録と一致する。
- 実行して確認。CI の最初の実行は、`rust`、`web`、`e2e`、`ci-ok` の 4 つとも成功した。画面のテストは、Chromium の通常の起動で通った。
- 実行して確認。その実行で、wasm-pack 0.15.2 は Linux の上で `cargo install` を使い、187 個の crate を 2 分 10 秒でコンパイルした。`web` は 190 秒、`e2e` は 189 秒かかった。CLI の依存から警告が 7 行出た。
- 実行して確認。cache の step を足したあと、cache が当たらない実行は `web` が 243 秒、`e2e` が 242 秒だった。同じ commit をやり直して cache が当たった実行は、`web` が 77 秒、`e2e` が 66 秒で、CLI のコンパイルは起きず、検査からの警告は 0 行だった。
