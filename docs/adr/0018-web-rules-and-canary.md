# ADR-0018: web の規則は、本物の設定に canary を通して守る

- 状態: 採用。ADR-0003 の TypeScript 側の「守らせる仕組み」と、ADR-0007 の「`engine` の 1 か所は注釈つきで規則を止める」を改める。P3 で足した規則は ADR-0019 にあり、canary は 66 件になった。seed を消す抜け道は ADR-0020 で塞ぎ、canary は 67 件になった。Vitest の module のキャッシュは ADR-0026 で切った。`.tsx` の canary 3 件は ADR-0032 で足し、71 件になった
- 日付: 2026-12-26

## 背景

ADR-0003、0007、0009 は、`web/` の TypeScript に守らせる規則を決めた。ディレクトリの間の依存の向き、`domain` の純粋さ、型アサーションの禁止、テスト名の 3 層である。

Rust 側では、規則を書いただけでは守られなかった (ADR-0015)。全検査が緑のまま規則を破る方法が 3 つ見つかった。web 側も同じ目で調べた。規則を 1 つずつ外したり、抜け道を 1 つずつ試したりして、検査が落ちるかを見た。

## 決定

### canary は本物の設定で動かす

- `web/canary/src/` は `web/src/` と同じ並びのディレクトリを持つ。`domain`、`ui`、`engine`、`generated`、`app` である。それぞれに、規則を 1 つだけ破ったファイルを置く。
- `web/canary/check.js` は、`web/canary/` の中から ESLint、dependency-cruiser、tsc を呼ぶ。設定は `--config ../eslint.config.js` のように、本物のファイルを指す。設定の中の `src/domain/**` というパスは、canary の `src/domain` に当たる。
- 報告された違反の一覧が `web/canary/expected.txt` と一致しなければ落とす。足りないとき、余るとき、1 つも報告されないとき、どれも落とす。
- 通常の検査は `canary/` を見ない。

### 設定を置ける場所を 1 か所にする

- `Makefile` は、どの道具にも設定のファイルを名指しで渡す。ESLint と Prettier は、渡さないと、下のディレクトリに置いた設定を優先する。
- ESLint の行内の設定を無効にする (`noInlineConfig`)。`// eslint-disable` は効かない。規則を止める必要があるときは、設定のファイルに、対象のファイルを名指しして書く。
- `@ts-expect-error`、`@ts-ignore`、`@ts-nocheck` は、理由を書いても禁止する。型の誤りを確かめるテストは `expectTypeOf` で書く。

### 記録より増やした規則

抜け道を試して、緑のまま通ったものを塞いだ。規則の全体は `web/canary/expected.txt` の 56 行が示す。

| 領域 | 規則 | 塞いだ抜け道 |
| --- | --- | --- |
| 依存 | `src` の外への import は、`package.json` に書いたパッケージと Node の組み込みだけ | 宣言していないパッケージの import |
| 依存 | `src` の直下と、表にないディレクトリにファイルを置けない | `src/utils/` のような、表の外の置き場所 |
| 依存 | vitest を import できるのは `*.test.ts` だけ | `*.spec.ts` など、テストの規則が当たらない名前 |
| 依存 | `import()` の相手は文字列で書く。`new URL(…, import.meta.url)` は `./` で始める | 式で組み立てた、調べられない import |
| 純粋さ | `Date` と `Math` は、メンバーを名指しして使う | `const M = Math` のような別名 |
| 純粋さ | `domain` に見せる名前は ECMAScript のものだけ。`import.meta` も禁止 | `fetch`、`document`、`eval` など |
| 純粋さ | `domain` の中のテストにも同じ規則を当てる | テストの中の時計と乱数 |
| テスト | vitest から取り込めるのは `describe`、`it`、`test`、`expect`、`expectTypeOf`、`fc` だけで、名前を変えない | `it` の別名 |
| テスト | 変形は `it.each` と `test.prop` だけ | `it.only`、`it.skip` |
| テスト | 題名は文字列で書く。1 段目の `describe` は関数名だけ | 式で組み立てた題名 |
| 型 | `tsconfig` の `noUncheckedIndexedAccess`、`exactOptionalPropertyTypes`、`verbatimModuleSyntax` にも canary を置く | 設定から消しても緑のまま |

`vi` や `beforeEach` を使いたくなったら、取り込める名前の一覧を設定で書き換える。その変更は差分として見える。

## 理由

- canary が設定の複製を使うと、本物の設定から規則を消しても気づけない。Rust 側で同じ誤りを 1 度した (ADR-0014)。
- 規則を止める手段が設定のファイルだけなら、止めた箇所はすべて 1 つのファイルの差分に出る。

## 捨てた案

- canary のために設定を複製する。本物の設定の変更を検出できない。
- 行内の `eslint-disable` を、理由を書けば許す。理由の妥当さは機械では判定できず、レビューに頼ることになる。

## 影響

- ADR-0007 は、JSON を型に読み替える `engine` の 1 か所で、注釈つきで規則を止めるとしていた。行内の注釈は効かなくなったので、設定のファイルにそのファイルを名指しした例外を書く。計画の P3 で足す。
- 計画の P3 は、`web/.dependency-cruiser.cjs` に Wasm のパッケージを、`web/tsconfig.json` に DOM の型を足す。P3 の「触ってよい場所」にこれらを加えた。
- `skipLibCheck` を有効にしている。vite や vitest の型定義が、入れていない Node と DOM の型を必要とするからである。自分で書いた `.d.ts` の誤りは検出されない。
- 塞いでいない抜け道がある。
  - 主張を確かめていない型ガードと、`declare const x: Brand`。
  - `domain` の中の `new Intl.DateTimeFormat().format()` (時計を読む)、`toLocaleString()`、module の直下の `let`。
  - 網羅的な `switch` の代わりに書いた `if`。
  - `// prettier-ignore`。
  - `vitest.setup.ts` から seed を消すこと。
  - 製品のコードが `*.test.ts` を import すること。
  - canary を置いていない `strictTypeChecked` の規則を、設定で止めること。

## 確認

Node 26.13.1、TypeScript 6.0.3、ESLint 10.17.0、dependency-cruiser 18.9.1 で確かめた。

- 実行して確認。`make web` は通り、出力に警告はない。canary の検査は 56 件の違反を報告する。
- 実行して確認。委任先が、設定の規則と項目を 1 つずつ外す変更を 46 通り試した。44 通りで canary の検査が落ち、外した規則の名前を出した。残りの 2 通りは、外しても挙動が変わらない項目だった。TypeScript 6 が既定で有効にする `strict` と、DOM の型を足すまで効かない `parserOptions.lib` である。
- 実行して確認。こちらで別に 11 通りに壊し、11 通りとも対応する検査が落ちた。型アサーション、`domain` から `ui` への import、宣言していないパッケージ、`describe` の外の `it`、行内の `eslint-disable`、入れ子の ESLint の設定、`*.spec.ts`、整形の崩れ、そして本物の設定から ESLint の規則、依存の規則、`tsconfig` の項目を 1 つずつ消す 3 通りである。
- 実行して確認。見本のテストは 3 層の題名で表示され、fast-check の seed は 2 回とも `20261225` だった。
- 未確認。`.tsx` と React の部品を含むコードでは走らせていない。計画の P11 で確かめる。
