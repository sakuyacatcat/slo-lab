# ADR-0039: 経路の確認用の `echo` をエンジンから消す

- 状態: 採用。ADR-0019 の「`echo` は、本物の公開関数が入る段階で消す」と、ADR-0032 の「画面からだけ外す」を済ませる
- 日付: 2026-12-27

## 背景

`echo` は、受け取った JSON を parse して同じ内容を返す関数である。エンジンの中身を書く前に、Rust から Wasm、Worker、画面までの経路を通すために入れた (ADR-0019)。

本物の入口は 7 つ入った。画面は、計画の P11 から `echo` を呼んでいない (ADR-0032)。エンジンと Worker には残っていた。

## 決定

- `echo` を消す。Rust の module、ネイティブのテスト、`fixtures/echo/`、生成した TypeScript の型、Worker の呼び出し、Vitest のテストである。
- `echo` が確かめていた経路は、本物の入口のテストが確かめる。

## 理由

- 使わない入口は、公開する Wasm に入り、型の生成と検査の対象であり続ける。
- `echo` が確かめていたことは、どれも本物の入口が確かめている。次の表のとおりである。

| `echo` が確かめていたこと | いま確かめているテスト |
| --- | --- |
| Rust と実物の Wasm が、同じ入力に同じバイト列を返す | `web/src/engine/` の `spec`、`batch`、`check`、`simulate`、`assess` のテスト。`fixtures/` の入力を両方に通す |
| JSON でない入力と、形の違う入力を、別の誤りで返す | `fixtures/spec/invalid-json` と `fixtures/spec/wrong-shape` |
| Worker を通して、実物の Wasm の結果が届く | `web/src/engine/` の、`client.ts` から `worker.ts` を通すテスト |
| ビルドした画面で、Worker の中の Wasm が動く | `web/e2e/` の画面のテスト |
| 応答が `domain` の `Result` に代入できる型である | `parse*Response` の型のテスト |

## 捨てた案

- 残す。経路だけを確かめる軽いテストとして使える。本物の入口のテストが同じ経路を通るので、足すものがない。

## 影響

- `EchoCount` は、`ts-rs` に独自の型を書かせる例だった。名前つきの数の型である。消したので、この書き方を使う型は、いまはない。使うときは、ADR-0019 と git の履歴を見る。
- ADR-0019 と、計画の P4 の記録には、`echo` の名前が残る。書いた時点の記録なので、書き換えない。

## 確認

- 実行して確認。`echo` を消したあとも、`make check` は通る。
- 実行して確認。`git grep -w -i echo` が出すのは、`docs/adr/` と `docs/plan.md` の記録と、Makefile と workflow のシェルの `echo` コマンドだけである。関数、型、fixture への参照は残っていない。
