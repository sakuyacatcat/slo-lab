# ADR-0016: 検査のコマンドは Makefile に 1 か所で書き、CI は make を呼ぶ

- 状態: 採用。領域 `e2e` と、検査ではない target `web-gen-write` は ADR-0019 で足した。領域 `scheduled` は ADR-0020 で足した。`make check` には入らない。領域 `issue` と、検査ではない target `issue-forms-write` は ADR-0021 で足した。検査ではない target `fixtures-write` は ADR-0023 で足した。定期実行の変異テストだけは、1 つの検査を複数の job に分けて呼ぶ (ADR-0027)
- 日付: 2026-12-26

## 背景

SLO Lab の CI は、整形、lint、テスト、依存の規則、canary の 5 つの検査を走らせる。最初の版は、5 つのコマンドを CI の workflow に 1 行ずつ書いていた。開発者が手元で同じ検査をするには、同じ 5 つのコマンドを覚えて打つことになる。

コマンドの一覧が workflow と開発者の頭の 2 か所にあると、ずれる。検査を 1 つ足して workflow に書き忘れると、CI は緑のまま、その検査を走らせない。

## 決定

- 検査のコマンドを書く場所は、リポジトリ直下の `Makefile` だけにする。
- 1 つの検査が 1 つの target になる。名前は「領域-検査」にする。Rust は `rust-fmt`、`rust-lint`、`rust-test`、`rust-deny`、`rust-canary` である。
- 領域ごとに、その検査をすべて走らせる target を持つ。Rust は `rust` である。`check` は全領域を走らせる。
- CI の job は領域ごとに 1 つで、検査の step は `make --keep-going <領域>` の 1 つだけにする。workflow に検査の一覧を書かない。
- toolchain と補助の道具を入れる step は、workflow に残す。CI の実行環境に固有の手順だからである。
- target を付けずに `make` を呼ぶと、target の一覧を出す。検査は走らせない。
- `Makefile` は GNU Make 3.81 で動く書き方にする。macOS に最初から入っている版である。並列実行は止める。

## 理由

- 一覧が 1 か所なので、手元と CI がずれない。target を `rust` に足せば、CI も走らせる。
- `--keep-going` は、1 つの検査が落ちても残りを走らせる。1 回の実行で、落ちた検査がすべて分かる。
- make は macOS にも CI の実行環境にも最初から入っている。追加の道具が要らない。

## 捨てた案

- CI の step を target ごとに分ける。GitHub の画面で、どの検査が落ちたかが step の色で分かる。しかし一覧が workflow にも残り、ずれを防ぐ検査が別に要る。
- `just` や `cargo xtask` を使う。`just` は追加の道具になる。`cargo xtask` は Rust の領域にしか向かない。
- npm の scripts にまとめる。Rust だけを触る開発者に Node が要る。

## 影響

- GitHub の画面では、検査が 1 つの step に見える。落ちた検査は、ログの `make: *** [rust-lint] Error` の行で探す。
- 手元の `make rust` は、最初の失敗で止まる。全部を見たいときは `make --keep-going rust` と打つ。
- web の領域を足すとき (計画の P2) は、`web-` で始まる target と `web` を足し、`check` に `web` を足す。CI の web job は `make --keep-going web` を呼ぶ。
- ADR-0006 と ADR-0014 に書いた検査のコマンドは、`Makefile` の中身として生きている。呼ぶ入口が make に変わった。

## 確認

Rust 1.101.0 で確かめた。手元の make は GNU Make 3.81 である。

- 実行して確認。`make` は 8 つの target の一覧を出して終わる。
- 実行して確認。`make rust` は 5 つの検査を順に走らせて成功する。
- 実行して確認。整形を崩し、`unwrap()` を呼ぶ関数を 1 つ足した。`make rust` は `make: *** [rust-fmt] Error 1` で止まった。`make --keep-going rust` は `rust-fmt` と `rust-lint` の両方を失敗として出し、残りの 3 つも走らせ、失敗で終わった。
- 実行して確認。CI の `rust` job は、検査の step が `make --keep-going rust` の 1 つになり、22 秒で成功した。その step のログに、テスト 4 件の成功、cargo-deny の成功、canary 41 件の報告が出ている。警告は 0 件だった。
