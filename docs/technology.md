# 技術選定と、その理由

このプロジェクトが選んだ技術と、その選び方がなぜ妥当かを、1 か所にまとめる。判断の正本は [ADR](adr/README.md) である。この文書は、ADR をまたいで読むための案内で、ADR と食い違ったら、ADR が正しい。

**いちばん大事なこと。** エンジンを Rust で書き、Wasm にしてブラウザで動かしている。その理由は、速度ではない。型と、機械によらない計算結果と、「テストした物と配る物が同じコードである」ことである ([ADR-0062](adr/0062-rust-for-types-and-determinism-not-speed.md))。

## 選定を決めた前提

技術は、次の 4 つの前提から選んだ。

1. **サーバーを持たない。** GitHub Pages で配る。配れるのは、静的なファイルだけである。計算は、すべて利用者のブラウザで行う ([ADR-0002](adr/0002-rust-engine-react-ui-wasm-boundary.md))。
2. **同じ入力から、同じ答えを出す。** 同じ URL を開いた人が、同じ数字を見る。機械やブラウザで答えが変わると、URL を渡して話ができない ([ADR-0005](adr/0005-determinism.md))。
3. **誤った「満たす」が、いちばん困る。** このツールは、構成が信頼性の要求を満たすかを答える。答えが間違っていると、使う理由がなくなる。
4. **人が読み切れない量のコードを、検査で守る。** コードの多くを、AI のエージェントが書く。規則は、文書ではなく、落ちる検査で持つ ([ADR-0016](adr/0016-checks-run-through-make.md)、[ADR-0018](adr/0018-web-rules-and-canary.md))。

## 全体の形

```mermaid
flowchart LR
  subgraph main["画面のスレッド (TypeScript)"]
    ui["入力欄、構成図、所見<br/>React + Cloudscape"]
    store["store<br/>画面の状態、URL"]
    domain["domain<br/>単位の変換、文"]
  end
  subgraph worker["Web Worker"]
    relay["取り次ぎ<br/>約 30 行"]
    subgraph wasm["Wasm (Rust)"]
      boundary["slo-wasm<br/>JSON の読み書き"]
      core["model, template, kernel,<br/>check, sim, assess"]
    end
  end
  ui --> store
  store --> domain
  store -- "JSON の文字列" --> relay
  relay --> boundary
  boundary --> core
  core --> boundary
  boundary -- "JSON の文字列" --> relay
  relay --> store
```

- 画面のスレッドは、入力を受け取り、結果を見せる。計算はしない。
- Worker は、依頼を Wasm に取り次ぐだけである。
- Wasm の中の Rust が、検証、検査、シミュレーション、判定をする。

## 選定の一覧

| 領域 | 選んだもの | 理由 | 捨てた案 | ADR |
| --- | --- | --- | --- | --- |
| エンジンの言語 | Rust 1.101.0 (edition 2024) | 値の範囲と場合分けを型で縛れる。計算結果を機械によらず同じにできる | TypeScript で書く | [0002](adr/0002-rust-engine-react-ui-wasm-boundary.md)、[0062](adr/0062-rust-for-types-and-determinism-not-speed.md) |
| ブラウザでの実行 | Wasm (`wasm32-unknown-unknown`)。wasm-pack 0.15.2、`wasm-bindgen` は 0.2.130 に固定 | サーバーなしで、Rust のエンジンを動かせる | サーバーで計算する | [0002](adr/0002-rust-engine-react-ui-wasm-boundary.md)、[0019](adr/0019-wasm-boundary-build-and-checks.md) |
| 境界の形 | JSON の文字列を受け取り、JSON の文字列を返す関数 7 つ | 境界のテストが、ファイルの比較になる。道具の版が変わっても、形が変わらない | 構造体を直接渡す | [0002](adr/0002-rust-engine-react-ui-wasm-boundary.md)、[0019](adr/0019-wasm-boundary-build-and-checks.md) |
| 境界の型 | Rust の型から `ts-rs` で生成し、commit する | 型を 2 か所に手で書かない。生成物が古いと、検査が落ちる | TypeScript の型を手で書く | [0011](adr/0011-wasm-build-and-type-generation.md)、[0019](adr/0019-wasm-boundary-build-and-checks.md) |
| 計算のスレッド | Web Worker | 計算のあいだ、画面が固まらない | 画面のスレッドで呼ぶ | [0002](adr/0002-rust-engine-react-ui-wasm-boundary.md) |
| 画面 | React 19、TypeScript 6.0、Vite 8 | 部品は、状態から描くだけにできる | | [0002](adr/0002-rust-engine-react-ui-wasm-boundary.md)、[0007](adr/0007-typescript-lint-and-format.md) |
| 画面の状態 | 自前の store。React の外に置く | エンジンと時計を引数で受け取るので、ブラウザなしでテストできる | 状態を部品に持たせる | [0032](adr/0032-web-screen-state-and-layout.md) |
| デザインシステム | Cloudscape | 設定を入れて状態を読む、技術者向けの画面のための部品と指針が揃っている | Radix Themes、Carbon、Primer | [0012](adr/0012-design-system-cloudscape.md) |
| パッケージ管理 | npm (Node 26 に付いてくる版) | 道具が 1 つ減る。install script を実行しない設定にできる | pnpm | [0017](adr/0017-npm-for-web-packages.md) |
| 配信 | GitHub Pages。main に入るたびに配り、公開した URL をブラウザで開いて確かめる | サーバーが要らない。テストしたファイルと、配るファイルが、同じ target から出る | | [0033](adr/0033-pages-deploy-and-notices.md) |
| 決定性 | 自前の乱数、`libm`、順序の決まる入れ物 (`BTreeMap`) | 外部の乱数は、版で列が変わりうる。標準の数学関数は、環境で最後の桁が違いうる | `rand` を使う | [0005](adr/0005-determinism.md)、[0026](adr/0026-simulator-generator-recovery-limit.md) |
| 検査の入口 | `Makefile` | 手元と CI が、同じコマンドを呼ぶ | CI の設定に直接書く | [0016](adr/0016-checks-run-through-make.md) |
| 依存の更新 | Dependabot。CI が通れば、マージしてよい | 更新を溜めない | 手で上げる | [0010](adr/0010-dependency-updates-mergeable-on-green-ci.md)、[0020](adr/0020-scheduled-checks-and-dependabot.md) |

テストと lint の道具は、次の節にある。

## 検査の道具

| 層 | 確かめること | Rust | TypeScript |
| --- | --- | --- | --- |
| 例示テスト | 代表値での振る舞い | `cargo test` | Vitest |
| 性質ベーステスト | どの入力でも成り立つ性質 | `proptest` | `fast-check` |
| 正解データ | 既知の入力に対する出力の全体 | `fixtures/` の JSON | 同じ `fixtures/` を、実物の Wasm に通す |
| 画面 | ビルドした物が、ブラウザで動く | | Playwright、axe |
| 変異テスト | テストが、不具合を見つけられる | `cargo-mutants` | 入れていない |
| 整形と lint | 書き方の規則 | rustfmt、clippy、cargo-deny | Prettier、ESLint、dependency-cruiser |
| canary | 上の規則が、今も効いている | わざと規則を破ったファイル | 同じ |

いまの件数は、Rust のテストが 641 件、Vitest が 296 件、ブラウザのテストが 70 件、公開した URL に対するテストが 9 件である。

判断は [ADR-0006](adr/0006-rust-lint-and-format.md)、[ADR-0007](adr/0007-typescript-lint-and-format.md)、[ADR-0008](adr/0008-test-strategy.md)、[ADR-0015](adr/0015-architecture-test-owns-rust-dependency-rules.md)、[ADR-0018](adr/0018-web-rules-and-canary.md) にある。

## Rust と TypeScript の分担

**決まりは 1 つである。判定に関わる計算は、Rust だけが持つ。TypeScript は、同じ計算を写さない。**

| | Rust | TypeScript |
| --- | --- | --- |
| 役割 | 構成を受け取り、判定と根拠を返す | 入力を受け取り、結果を見せる |
| 持つもの | 値の検証、状態遷移のモデル、検査器、シミュレーター、所見、テンプレート、既定の構成 | 単位の変換 (パーセントと割合、ミリ秒と秒)、文、画面の状態、URL、比較の表示 |
| 行数 (テストを除く) | 約 8,000 行。うち約 2,000 行は、境界の `slo-wasm` | 約 4,600 行。うち約 600 行は、生成した型 |

写さない、というのは、次のようなことである。

- 値の範囲は、画面に書かない。範囲の外の値は、エンジンが、項目の場所つきで断る。画面は、その場所を入力欄に結び付ける ([ADR-0032](adr/0032-web-screen-state-and-layout.md))。
- 既定の構成は、エンジンが返す。TypeScript に書かない。
- batch の「checkpoint の間隔から Item の数を決める」計算は、画面ではしない。入力をエンジンに渡して、作った構成を受け取る ([ADR-0036](adr/0036-batch-screen-takes-template-input.md))。

同じ計算を 2 か所に持つと、片方だけを直して、食い違う。

## Wasm と Worker の役割

この 2 つは、別の問題を解いている。互いに独立である。

| | 解いている問題 | なかったら |
| --- | --- | --- |
| Wasm | Rust で書いたエンジンを、ブラウザで動かす | サーバーが要る |
| Worker | 計算を、画面とは別のスレッドで動かす | 計算のあいだ (0.4 秒から数秒)、入力もスクロールも固まる |

エンジンを TypeScript で書いたとしても、Worker は、同じ理由で要る。

1 回の操作は、次の順に進む。

1. 利用者が、入力欄を変える。
2. 画面のスレッドが、構成を JSON の文字列にして、Worker に送る。
3. Worker が、Wasm の関数を呼ぶ。
4. Wasm が、検証、検査、シミュレーションをして、JSON の文字列を返す。
5. Worker が、その文字列を、そのまま画面のスレッドに返す。
6. 画面のスレッドが、文字列を読み、形を確かめて、表示する。

Wasm を読み込むのは、Worker だけである。Worker が落ちたら、画面に誤りとして出す。

## Rust を選んだことは、妥当か

### 速度は、理由にならない

検査器を JavaScript で独立に書いたものと、実物の Wasm を、同じ構成で比べた。状態が 37,092 個の構成で、JavaScript は 532 ms、Wasm は 762 ms だった。Wasm のほうが仕事は多いので、対等な比較ではない。それでも、「Rust にしたから桁が違う」とは言えない。数字と条件は、[ADR-0062](adr/0062-rust-for-types-and-determinism-not-speed.md) にある。

この規模の計算は、TypeScript でも足りる。**TypeScript だけでも、作れた設計である。**

### 効いている理由

1. **型。** 値は、意味ごとの型で持つ。割合は 0 から 1、個数は整数、というように、作るときに確かめる。場合分けの漏れは、コンパイルで止まる。`unwrap`、`panic!`、型の読み替え (`as`) は、lint で禁じている ([ADR-0004](adr/0004-domain-types-newtype-brand-result.md))。TypeScript の数は 1 種類で、範囲は実行時に確かめることになる。
2. **機械によらない計算結果。** 数学関数を `libm` に固定している。JavaScript の `Math.log` などは、ブラウザで最後の桁が違いうる。TypeScript で同じことをするには、数学関数を自前で持つことになる。
3. **テストした物と、配る物が同じコードである。** テストと変異テストは、ネイティブの Rust で回す。変異テストは、数分で終わる。配るのは、同じコードの Wasm である。

### 払っている費用

- 境界のコードが、Rust の 4 分の 1 を占める。エンジンに項目を足すたびに、境界も直す。
- 道具が 2 系統要る。Rust と Node である。
- 配る量が増える。Wasm は、gzip 後で約 226 kB である。最初に転送する量の 3 割ほどにあたる。上限は 500 kB で、検査で守る ([ADR-0051](adr/0051-wasm-size-limit.md))。
- ネイティブと Wasm の食い違いを、検査で防ぐ必要がある。

### 妥当と言える根拠

- **ネイティブと Wasm は、同じ答えを返す。** `fixtures/` の入力と出力を、Rust のテストと、実物の Wasm を呼ぶ Vitest の両方が読む。バイト列まで一致する。
- **分担は、守れている。** 2 回目の敵対レビュー ([design.md](design.md)) で見つかった不具合は、場所で分かれた。判定の誤りは、すべて Rust の中にあった。TypeScript の誤りは、「欄に書いた 99.9 が、0.9990000000000001 になって渡る」という、単位の変換のものだった。判定の計算が TypeScript に漏れていれば、判定の誤りが両方に出る。
- **検査器は、独立の実装と一致した。** 同じレビューで、担当が別に書いた探索と、約 6,700 の構成で、判定と、最短の反例の長さが一致した。
- **速度は、足りている。** 実物の Wasm を node で測って、既定の Web の所見は 0.38 秒である。検査器が上限の 10 万状態まで調べても、約 2 秒である。

### Rust の利点が、もっと効く場面

このプロジェクトのいまの使い方は、Rust の利点が小さい側にある。次の場面では、差が大きくなる。

| 場面 | なぜ差が出るか | このプロジェクトでは |
| --- | --- | --- |
| 大量のデータをメモリに持つ | Rust は、値を詰めて並べられる。JavaScript は、オブジェクトごとに管理の情報が付く | 状態の数の上限は 10 万で、どちらでも収まる |
| GC の停止が困る | Rust には GC がない | 困っていない |
| 同じコードを、ブラウザの外でも使う | ネイティブの実行ファイルにできる | テストと変異テストで、使っている |
| メモリを共有する並行処理 | Rust は、取り合いをコンパイルで止める | 使っていない |

並行処理は、ブラウザでは差になりにくい。メモリを共有するスレッドを Wasm で使うには、配る側が特定の HTTP ヘッダーを付ける必要がある。GitHub Pages は、ヘッダーを決める設定を持たない、と理解している。このプロジェクトでは、試していない。共有しない並行処理 (Worker を複数立てて、場面や seed ごとに分ける) なら、言語の差は出ない。

## ほかの選定は、妥当か

- **境界を JSON の文字列にしたこと。** 境界のテストが、入力のファイルと、期待する出力のファイルの比較になった。同じファイルを、Rust と TypeScript の両方が読む。費用は、文字列にする時間と、境界のコードである。時間は、測っていない。呼び出しは、操作 1 回につき数回である。
- **知らない項目と、形の違う入力を、境界で断ること。** 書き間違えた項目を黙って捨てると、書いたつもりの値が使われない ([ADR-0047](adr/0047-reject-unknown-fields.md)、[ADR-0059](adr/0059-limits-and-misread-inputs.md))。
- **状態を React の外に置いたこと。** store のテストは、ブラウザなしで、応答と時計を手で進めて書けている。
- **Cloudscape。** 合否の表示、手順の表示、入力の誤りの見せ方を、部品と指針に任せている。自分で作法を作っていない。費用は、配る量である。画面の CSS は gzip 後で約 233 kB、JavaScript は約 290 kB ある。JavaScript には、React と、このプロジェクトのコードも入っている。Cloudscape だけの分は、測っていない。
- **検査を `Makefile` に 1 か所で書くこと。** 手元で通った検査は、CI でも通る。ずれる場所がない。
- **canary。** lint の設定を変えたときに、規則が効かなくなったことに気づける。わざと規則を破ったファイルが、報告されなくなれば、検査が落ちる。

## 弱いところ、確かめていないこと

- **シミュレーターの速度は、JavaScript と比べていない。** 比べられる実装がない。
- **画面のテストは、Chromium だけで走らせている。** ほかのブラウザで、Wasm と Worker が同じに動くことは、確かめていない。
- **TypeScript には、変異テストを入れていない。** [ADR-0008](adr/0008-test-strategy.md) は StrykerJS を挙げたが、入っていない。TypeScript のコードは、手で 1 か所ずつ壊して、検査が落ちることを確かめている。
- **境界を JSON の文字列にした時間の費用は、測っていない。**
- **速度の比較に使ったスクリプトは、リポジトリに置いていない。** 数字を出し直すには、書き直すことになる。

## 見直す条件

次のどれかが起きたら、選定を見直す。

- **検査器の状態の数の上限を、数千万に上げる。** Item を 2 個以上にする、stage を複数にする、といった拡張である。状態を詰めて持てる Rust の利点が効く。逆に、Wasm のメモリの上限が、制約になる。
- **エンジンを、ブラウザの外で配る。** 多数の構成を CI でまとめて評価する、といった使い方である。ネイティブの実行ファイルにできる Rust の利点が効く。
- **境界のコードの手間が、エンジンの変更を遅らせる。** いまは、エンジンに項目を足すと、境界の型、変換、生成した型、画面の文を直す。これが重くなったら、境界の作り方を見直す。
- **1 回の所見に、数秒かかるようになる。** 場面や seed ごとに、Worker を分けることを考える。
