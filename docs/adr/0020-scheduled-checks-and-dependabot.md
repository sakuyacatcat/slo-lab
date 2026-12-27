# ADR-0020: 決定的にできない検査は週 1 回の定期実行に置き、依存の更新は Dependabot に任せる

- 状態: 採用。TypeScript の変異テストを入れないことは、計画の P11 で見直して保った (ADR-0032)。ADR-0008 の「TypeScript は StrykerJS で変異テストをする」と「コアを変更するプルリクエストでも変異テストを走らせる」を改める。Rust の性質テストを seed を変えて走らせる `scheduled-rust-pbt` は ADR-0023 で足した。workflow の job を 1 つから、変異テストを 4 つに分けた 6 つに改めたのは ADR-0027 である
- 日付: 2026-12-26

## 背景

ADR-0005 は、プルリクエストの合否を、リポジトリの中身だけで決まる検査で判定すると決めた。結果が時刻、乱数、外部のデータベースで変わる検査は、そこに混ぜない。ADR-0008 は、性質ベーステストと変異テストでテストの強さを確かめると決めた。ADR-0010 は、依存の更新を CI の合否だけで判断できるようにすると決めた。

この 3 つを実際に組み立てた。組み立てる途中で、TypeScript の変異テストの道具について判断が要る事実が出た。

## 決定

### Dependabot

`.github/dependabot.yml` に 4 つの対象を書く。どれも週 1 回である。

| 対象 | 場所 | 追加の設定 |
| --- | --- | --- |
| `cargo` | `/` | なし |
| `npm` | `/web` | 開発用の道具を 1 つのプルリクエストにまとめる。`typescript` のメジャー更新を無視する (ADR-0007) |
| `github-actions` | `/` | なし |
| `rust-toolchain` | `/` | なし |

公開から日の浅い版を避ける `cooldown` は書かない。GitHub が既定で 3 日を適用する。

### 定期実行の検査

`Makefile` に領域 `scheduled` を置く。`make check` には入れない。

| target | 確かめること |
| --- | --- |
| `scheduled-pbt` | web の性質テストを、実行ごとに変わる seed で、10,000 回ずつ走らせる |
| `scheduled-rust-mutants` | `cargo-mutants` で Rust のコードを 1 か所ずつ壊し、どれもテストが落ちること。見逃しが 1 つでもあれば失敗する |
| `scheduled-rust-advisories` | `cargo deny check advisories` |
| `scheduled-web-audit` | `web/` の `npm audit` |

seed の扱いは次のとおり。

- `web/vitest.setup.ts` は、既定で固定の seed `20261225` と 100 回を使う。
- 環境変数 `VITE_FC_SEED` と `VITE_FC_NUM_RUNS` で上書きできる。`scheduled-pbt` は seed に現在の時刻を渡す。
- 落ちた性質テストは、使った seed を出力する。`make scheduled-pbt VITE_FC_SEED=<seed>` で再現できる。
- canary に、必ず落ちる性質テストを 1 つ置く。canary の検査は、その失敗の出力に固定の seed が載っていることを確かめる。`vitest.setup.ts` から seed を消すと、canary の検査が落ちる。

変異テストから除外する変異は、理由を添えて `.cargo/mutants.toml` に書く。今は除外がない。canary の crate は workspace の `default-members` にないので、対象にならない。

### workflow

`.github/workflows/scheduled.yml` は、次の 3 つで起動する。

- 毎週月曜の 6:23 (日本時間)。
- 手動。
- この検査を定義するファイルを変えるプルリクエスト。merge の前に試すためである。必須チェックではなく、`ci-ok` はこれを待たない。

job は 1 つで、検査の step は `make --keep-going scheduled` の 1 つである (ADR-0016)。step に 30 分の上限を付ける。

定期と手動の実行が失敗したら、issue を立てる。同じ題名の開いた issue があれば、そこにコメントを足す。プルリクエストでの実行では立てない。手動の起動には、わざと失敗させる入力 `fail` を 1 つ持たせる。issue を立てる仕組みが動くことを確かめるためである。

job の token には、issue を書く権限だけを足す。checkout は token を作業ツリーに残さない。検査が動かす依存のコードから、token を見えなくするためである。

`cargo-deny` 0.22.3 と `cargo-mutants` 27.1.0 は、release の tarball を SHA-256 を照合して入れる。

### TypeScript の変異テストは、今は入れない

ADR-0008 は `web/src/domain` を StrykerJS で調べるとしていた。今は入れない。画面のロジックが入る段階 (計画の P11) で、入れるかどうかを決め直す。

## 理由

- 結果が日によって変わる検査をプルリクエストに混ぜると、コードが変わっていないのに CI が落ちる日が出る。合否を根拠に依存の更新をマージできなくなる。
- 定期実行の失敗は、issue にしないと気づかれない。
- StrykerJS を入れない理由は 3 つある。
  - 入れると、`npm audit` が moderate の指摘を 5 件出す。根は `minimatch` と `qs` の 2 つである。`minimatch` は StrykerJS が古い範囲に固定していて、npm は「修正なし」と報告する。1 つ前の版の StrykerJS でも同じだった。
  - 入れると、入るパッケージが 175 個から 348 個に増える。
  - 対象の `web/src/domain` は今 23 行である。ロジックの本体は Rust にあり、Rust の変異テストは依存を増やさない単体の道具で動く。

## 捨てた案

- StrykerJS を入れ、`package.json` の `overrides` で `minimatch` を修正版に差し替える。試して、指摘は 0 件になり、StrykerJS も動いた。しかし、道具が自分で固定した依存を、別のメジャー版に差し替え続けることになる。`qs` の修正は lockfile の中にしか残らず、lockfile を作り直すと戻る。
- `npm audit` を、開発用の依存を除いて走らせる。今は全部が開発用の依存なので、何も調べなくなる。
- 変異テストをプルリクエストごとに走らせる。対象が増えると時間がかかる。まず週 1 回で始める。

## 影響

- Dependabot が設定を読むのは、既定のブランチに入ったあとである。4 つの対象が認識されたかは、merge のあとで確かめる。
- workflow の手動の起動も、既定のブランチに入ったあとでしか使えない。issue を立てる step が実際に動くかは、merge のあとに `fail` を付けて起動して確かめる。
- Dependabot が見ない版がある。workflow に書いた `cargo-deny`、`cargo-mutants`、`wasm-pack` の版と checksum である。手で上げる。
- 開発に使っている sandbox では、`scheduled-rust-advisories` が動かない。脆弱性の情報を git で取得するときに、sandbox が `.git/config` への書き込みを止める。sandbox の外か CI で走らせる。
- `web/package.json` を変えるプルリクエストでは、この workflow も走る。その日に新しい脆弱性が公表されていると、依存の更新と関係なく赤くなる。必須チェックではないので、merge は止めない。

## 確認

Rust 1.101.0、Node 26.13.1、cargo-mutants 27.1.0、cargo-deny 0.20.2 で確かめた。

- 実行して確認。`make scheduled-pbt` を 2 回走らせると、seed は `1798266277` と `1798266280` だった。`VITE_FC_SEED=5` を渡すと `5` を使った。`make web-test` は `20261225` を使った。
- 実行して確認。`make scheduled-rust-mutants` は 5 つの変異を試し、4 つをテストが検出し、1 つはコンパイルできない変異だった。見逃しは 0 で、18 秒かかった。
- 実行して確認。Rust のテストを、出力のバイト列ではなく長さだけを比べるように弱めた。`scheduled-rust-mutants` は、見逃した変異 4 つを場所つきで出して失敗した。
- 実行して確認。`vitest.setup.ts` から固定の seed を消すと、canary の検査が「報告されない」で落ちた。偽の性質を書くと、`scheduled-pbt` は seed と反例を出して落ちた。
- 実行して確認。`make scheduled-web-audit` は 0 件を返した。`make scheduled-rust-advisories` は、sandbox の外で `advisories ok` を返した。
- 実行して確認。`make check` は通り、定期実行の検査を 1 つも走らせない。web の canary は 67 件になった。
- 実行して確認。StrykerJS 10.2.0 と 10.1.1 を、別のフォルダで lockfile から作り直して `npm audit` にかけた。どちらも同じ 5 件を出した。StrykerJS なしでは 0 件だった。
- 実行して確認。依存の更新の予行演習として、`wasm-bindgen` を 0.2.130 から 0.2.129 に変えただけのプルリクエストを出した。CI の 4 つの job は、人の手を入れずに全部成功した。wasm-pack が対応する CLI の 0.2.129 を自分でビルドした。CLI の cache は当たらず、`web` は 239 秒、`e2e` は 207 秒だった。結果を記録して、merge せずに閉じた。
- 文書で確認。`cargo-mutants` 27.1.0 の SHA-256 は、GitHub の release の記録と一致する。2 つの YAML は、公開されている schema に合う。
- 実行して確認。この変更のプルリクエストで、workflow が GitHub の上で走って成功した。job は 50 秒で、検査の step は 28 秒だった。2 つの道具の checksum は一致し、`cargo-mutants` は Linux の上で 5 つの変異を試して見逃しが 0 だった。`cargo-deny` 0.22.3 は `advisories ok` を、`npm audit` は 0 件を返した。プルリクエストでの実行なので、issue は立てていない。
- 未確認。Dependabot が 4 つの対象を認識すること。issue を立てる step が実際に動くこと。どちらも merge のあとで確かめる。
