# SLO Lab

SLO を起点に、システムの構成を設計して検証する道具である。設計者が対策を 1 つ変えると、影響を受ける要求を示し、その根拠を反例か数字で見せる。

エンジンは Rust で書き、Wasm にしてブラウザの中で動かす。画面は TypeScript で書く。サーバーは持たない。

| 読むもの | 中身 |
| --- | --- |
| [docs/concept.md](docs/concept.md) | 構想メモの原文 |
| [docs/design.md](docs/design.md) | モデルの設計 |
| [docs/plan.md](docs/plan.md) | 実装の順番と、どこまで終わったか |
| [docs/technology.md](docs/technology.md) | 選んだ技術と、その理由のまとめ。Rust と TypeScript の分担、Wasm と Worker の役割 |
| [docs/adr/](docs/adr/README.md) | 道具と構造の判断。1 件 1 ファイル |

## いまの状態

2026-12-26 時点である。

- 入っているのは土台である。検査、CI、依存の更新、issue の登録の仕組みがそろった。計画の P0 から P4 と H1 にあたる。H1 は、merge のあとの確認が残っている。
- エンジンは、構成の仕様 `Spec` の型と検証まで入った。JSON の `Spec` を渡すと、誤りを場所つきで全部返す。知らない項目も、場所つきで断る ([ADR-0047](docs/adr/0047-reject-unknown-fields.md))。URL の `#spec=` の後ろに JSON を置くと、画面がその応答を表示する。動き方の定義 (kernel) も入った。状態、9 種類の手、3 つの性質である。検査器も入った。構成を JSON で渡すと、3 つの性質のそれぞれについて、成り立つか、最短の反例つきの違反か、調べきれなかったかを返す。シミュレーターも入った。構成と seed を渡すと、場面ごとに、成功、あきらめ、重複、欠損の件数と、障害からの回復か batch の完了時刻を返す。障害の時刻を変えて試した場面では、完了がいちばん遅くなった障害の時刻も返す。所見も入った。構成と seed を渡すと、検査器とシミュレーターの結果を、要求ごとの判定、根拠、仮定にまとめて返す。仕事量には、構成から決まる上限がある。重い構成は、途中で打ち切って「判定できない」と答えるか、入口で断る ([ADR-0038](docs/adr/0038-work-limits-from-the-spec.md))。
- 画面は、Web テンプレートと batch テンプレートのものが入った。左から、構成の入力、構成図、要求ごとの所見が並ぶ。対策を 1 つ変えると、判定か場面の答えが変わった要求に印が付き、行を開くと根拠が出る。「構成」の見出しで、Web と batch を切り替える。返事 (response、ack) を書き込みの前に返す構成も作れる。「データ消失なし」が破れる様子を見せる ([ADR-0042](docs/adr/0042-ack-order-on-the-screen.md))。処理時間がばらつくかどうかも切り替えられる ([ADR-0043](docs/adr/0043-service-time-distribution-on-the-screen.md))。処理役 (App、Worker) が何台あっても、検査は最後まで終わる。検査器は、処理役の番号だけが違う状態を 1 つにまとめて調べる ([ADR-0045](docs/adr/0045-check-up-to-processor-renaming.md))。障害の頻度 (年に何回) を入れると、期間に失敗する見込みの件数を見積もり、Availability の判定に入れる ([ADR-0046](docs/adr/0046-estimate-availability-from-fault-frequencies.md))。ピークが占める時間の割合も入れると、通常とピークを混ぜた 1 つの見積もりにする ([ADR-0049](docs/adr/0049-mix-normal-and-peak-in-the-estimate.md))。batch では、間に合う実行の割合の目標も入れると、1 回の実行が期限に間に合う確率を見積もって、Completion を判定する ([ADR-0048](docs/adr/0048-estimate-on-time-runs-for-batch.md))。入力欄の下の「場面と障害」を開くと、走らせる場面を足したり消したりでき、障害の種類と時刻、検査する障害の回数の上限を変えられる ([ADR-0044](docs/adr/0044-scenes-editor.md))。「いまの構成を基準にする」を押すと、そのあとの構成を基準と比べる。要求ごとに基準といまの判定が並び、違う入力の下に基準の値が出る ([ADR-0041](docs/adr/0041-compare-with-a-pinned-baseline.md))。Web の構成は URL の `#spec=` に、batch の入力は `#batch=` に入るので、URL を渡せば同じ構成を開ける ([ADR-0036](docs/adr/0036-batch-screen-takes-template-input.md))。
- GitHub Pages に配信する workflow が入った。`main` に入るたびに画面を配り、公開した URL を実物のブラウザで開いて確かめる ([ADR-0033](docs/adr/0033-pages-deploy-and-notices.md))。公開の URL は `https://sakuyacatcat.github.io/slo-lab/` である。

## 開発の仕組み

```mermaid
flowchart TD
    dev["開発者とエージェント"] -->|"手元で make check"| pr["プルリクエスト"]
    bot["Dependabot (週 1 回)"] --> pr
    pr --> ci
    subgraph ci["CI: 領域ごとに 1 つの job が make を呼ぶ"]
        rust["rust"]
        web["web"]
        e2e["e2e"]
        issue["issue"]
    end
    ci --> ok["ci-ok: 4 つの job が全部成功したか"]
    ok --> main["main"]
    cron["定期実行 (週 1 回)"] -->|"make scheduled"| main
    cron -->|"失敗したら"| report["issue を作る"]
```

### 検査は Makefile の 1 か所に書く

検査のコマンドは `Makefile` にだけ書く。手元も CI も同じ target を呼ぶので、ずれない ([ADR-0016](docs/adr/0016-checks-run-through-make.md))。

```bash
make
```

target の一覧を出す。検査は走らせない。

```bash
make check
```

4 つの領域を全部走らせる。

| 領域 | 確かめること | 道具 |
| --- | --- | --- |
| `rust` | 整形、lint、テスト、依存の版とライセンスと取得元、canary | rustfmt、clippy、proptest、cargo-deny、アーキテクチャテスト |
| `web` | 生成した型のずれ、整形、lint、型、依存の向き、テスト、canary | Prettier、ESLint、TypeScript、dependency-cruiser、Vitest、fast-check |
| `e2e` | ビルドした画面をブラウザで開いて操作したときの表示 | Vite、Playwright、axe |
| `issue` | issue forms のずれ、下書きの検査の canary | Python の標準ライブラリ |
| `scheduled` | 実行ごとに seed が変わる性質テスト、変異テスト、公表された脆弱性 | fast-check、proptest、cargo-mutants、cargo-deny、npm audit |

`scheduled` は `make check` に入らない。時刻や外部のデータベースで結果が変わるからである ([ADR-0020](docs/adr/0020-scheduled-checks-and-dependabot.md))。

### 規則が効いていることを canary で確かめる

lint や検査の規則は、設定を書いただけでは効いているか分からない。そこで、わざと規則を破った入力を置き、検査がそれを全部報告することを確かめる。報告が 1 つでも足りないと落ちる。

| 場所 | 中身 |
| --- | --- |
| `canary/rust/` | Rust の lint を破るコード。41 件 |
| `web/canary/` | TypeScript の lint、型、依存の向きを破るコード。71 件 |
| `issue/canary/` | 壊した定義の表と下書き。45 通り |

### コアとシェルを分け、依存の向きを固定する

入力だけから出力が決まるコードをコア、外の世界と話す薄い層をシェルと呼ぶ ([ADR-0003](docs/adr/0003-functional-core-and-dependency-direction.md))。値の条件は型で表し、失敗は戻り値で返す ([ADR-0004](docs/adr/0004-domain-types-newtype-brand-result.md))。

```
crates/
  model/  template/  kernel/  check/  sim/  assess/    コア
  wasm/                                                シェル。JSON、wasm-bindgen、型の出力
web/src/
  domain/      コア
  generated/   Rust の型から生成した TypeScript の型。手で書かない
  engine/      シェル。Worker、Wasm の初期化、JSON の境界
  ui/          React の部品。props を受けて描くだけ
  app/         シェル。状態、副作用、URL、組み立て
fixtures/      入力と期待する出力の JSON。Rust と TypeScript の両方が読む
```

依存してよい相手は表で決めてある。Rust はアーキテクチャテストが、TypeScript は dependency-cruiser が守る。

### Rust と TypeScript の境界を 3 つの検査で守る

- 型。Rust の型から TypeScript の型を生成する。`make web-gen` は作り直して、コミットされた `web/src/generated` と比べる。
- 値。`fixtures/` の同じ JSON を、ネイティブの Rust と実物の Wasm の両方に通し、出力のバイト列が一致することを確かめる。
- 画面。ビルドした成果物をブラウザで開いて操作し、Worker の中の Wasm が返した所見が出ることを確かめる。アクセシビリティの違反がないことと、見た目が基準のスクリーンショットと一致することも見る。

### CI

`.github/workflows/ci.yml` は、領域ごとに 1 つの job を持つ。検査の step は `make --keep-going <領域>` の 1 つだけである。`ci-ok` は 4 つの job を待ち、全部成功したときだけ成功する。

toolchain の版は `rust-toolchain.toml` と `.node-version` が決める。GitHub Actions は commit の番号で固定し、補助の道具は checksum を確かめてから使う。

### 依存の更新と定期実行

- Dependabot が週 1 回、`cargo`、`npm`、GitHub Actions、Rust の toolchain を見る。公開から 3 日たたない版は待つ。プルリクエストは同じ CI を通る。CI が通ればマージしてよい状態を目指している ([ADR-0010](docs/adr/0010-dependency-updates-mergeable-on-green-ci.md))。
- `.github/workflows/scheduled.yml` が週 1 回、`make scheduled` の検査を走らせる。日本時間の月曜 6 時 23 分である。変異テストは、変異を 4 つの job に分けて並べる ([ADR-0027](docs/adr/0027-mutants-in-parallel-jobs.md))。失敗すると issue を作る。同じ issue が開いていれば、コメントを足す。

### issue の登録

issue の種類と項目は、`issue/kinds.json` の 1 つの表で定義する ([ADR-0021](docs/adr/0021-issue-harness.md))。

- `.github/ISSUE_TEMPLATE/` の issue forms は、表から生成する。手で書かない。
- `python3 issue/tool.py show <下書き>` は、JSON の下書きを検査して、題、ラベル、本文を見せる。
- `python3 issue/tool.py create <下書き>` は、同じ検査をしてから登録する。検査を通らない issue を作る入口はない。
- 種類は 6 つである。未決の判断、作業、不具合、機能、調査、検査の穴。
- 関数型コアに触る機能と不具合は、事前条件、不変条件、事後条件が必須になる。

### エージェントと進める

- 判断は ADR に 1 件ずつ残す。主張ごとに「実行して確認」「文書で確認」「未確認」のどれかを付ける ([ADR-0001](docs/adr/0001-record-decisions-as-adrs.md))。
- `.claude/skills/issue/` は、issue を登録するときの聞き取りの手順である。足りない必須の項目だけを運用者に聞き、下書きを見せ、承認されてから登録する。
- `.claude/skills/deslop/` は、コミットの前に余計なコードを落とす手順である。

## 動かす仕組み

### いま動いている形

```mermaid
flowchart LR
    subgraph browser["ブラウザ"]
        ui["ui<br/>React の部品"]
        app["app (シェル)<br/>状態、URL、組み立て"]
        client["engine/client (シェル)<br/>JSON にして送り、応答を型に戻す"]
        subgraph worker["Web Worker"]
            glue["engine/worker<br/>Wasm の初期化"]
            wasm["slo-wasm (シェル)<br/>JSON の境界"]
            core["コアの crate<br/>model から assess まで"]
        end
    end
    app --> ui
    app --> client
    client -->|"JSON の文字列"| glue
    glue --> wasm
    wasm --> core
    wasm -->|"JSON の文字列"| client
```

- 画面のスレッドは計算をしない。要求を JSON の文字列にして Worker に送る。
- 画面の状態は、React の外の store が持つ ([ADR-0032](docs/adr/0032-web-screen-state-and-layout.md))。入力が止まってからエンジンを呼び、古い応答は捨てる。値の範囲は画面に書かず、エンジンが返した誤りを入力欄の下に出す。
- Worker は Wasm を 1 回だけ初期化し、要求を Wasm に渡して、応答の文字列を返す。
- Wasm の境界を通るのは文字列だけである。型は Rust から生成するので、両側で同じ形になる。
- コアは 6 つの crate である。`Spec` の型と検証 (`slo-model`)、テンプレート (`slo-template`)、動き方の定義 (`slo-kernel`)、検査器 (`slo-check`)、シミュレーター (`slo-sim`)、所見 (`slo-assess`)。`slo-wasm` の入口は、`parseSpec`、`defaultWebSpec`、`batchSpec`、`defaultBatchSpec`、`check`、`simulate`、`assess` の 7 つである。

ビルドは 2 段である。`wasm-pack` が `crates/wasm` を `web/wasm/` に出し、Vite が `web/dist/` にまとめる。成果物は 5 つのファイルである。

| ファイル | 中身 | 手元のビルドでの大きさ |
| --- | --- | --- |
| `index.html` | 入口 | 0.4 kB |
| `assets/index-*.js` | 画面のコード。React と Cloudscape を含む | 1,009 kB。gzip 後は 282 kB |
| `assets/index-*.css` | Cloudscape の見た目と、埋め込みのフォント | 1,142 kB。gzip 後は 234 kB |
| `assets/worker-*.js` | Worker のコード | 3.8 kB |
| `assets/slo_wasm_bg-*.wasm` | エンジン | 707 kB。gzip 後は 176 kB |

この成果物を、CI の `e2e` job が Playwright で開いて確かめている。

### GitHub Pages に載せたときの形

```mermaid
flowchart LR
    main["main への merge"] --> build["workflow: make web-build"]
    build --> pages["GitHub Pages<br/>静的なファイルだけを配る"]
    pages --> verify["workflow: 公開した URL を<br/>Playwright で開いて確かめる"]
    pages -->|"HTML、JavaScript、Wasm"| user["利用者のブラウザ<br/>計算は全部ここでする"]
```

- Pages が配るのは、上の 5 つの静的なファイルと、ライセンスの一覧 `licenses.txt` だけである。サーバーで動くコードはない。
- 利用者が入力した構成は、ブラウザの外に出ない。検査もシミュレーションも、ブラウザの中の Worker が行う。構成は URL の `#` の後ろに入り、`#` の後ろはサーバーに送られない。
- ファイルは互いを相対パスで指す。置き場所の名前は、ビルドのどこにも書いていない。
- 配るファイルは `make web-build` が作る。画面のテストが開くのと同じファイルである。
- 配信のあと、workflow が公開した URL を開く。冪等を外すと反例が出ること、batch を選んで checkpoint を外すと Completion が「満たさない」に変わり、その URL を開き直せること、基準と違う構成にすると違いの印が出て、基準つきの URL を開き直せること、場面を 1 つ消すと根拠の場面が減ること、頻度から見積もるを入れると見積もりが出ること、ライセンスの一覧が取れること、最初の表示までに転送する量が 2 MB 以下であることを確かめる。

## 手元で動かす

要るもの。

- `rustup`、`cargo-deny`、`wasm-pack`、`cargo-mutants`。入れ方は [ADR-0013](docs/adr/0013-rust-toolchain-via-rustup.md) にある。
- Node。版は `.node-version` にある。
- `python3` と GNU Make。

最初に 1 回。ブラウザは `.playwright-browsers/` に入れる。`Makefile` がそこを探すからである。

```bash
rustup toolchain install
```

```bash
cd web && npm ci && PLAYWRIGHT_BROWSERS_PATH="$PWD/../.playwright-browsers" node_modules/.bin/playwright install --only-shell chromium
```

そのあと。

```bash
make check
```

画面を手元で開く。Wasm を作ってから、開発用のサーバーを立てる。

```bash
make web/wasm/slo_wasm_bg.wasm && cd web && node_modules/.bin/vite
```
