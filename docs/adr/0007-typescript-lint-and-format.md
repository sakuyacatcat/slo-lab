# ADR-0007: TypeScript は ESLint、Prettier、dependency-cruiser で検査し、TypeScript は 6 系に固定する

- 状態: 採用。パッケージ管理と `@vitest/eslint-plugin` の版は ADR-0017 で、規則を止める方法と追加の規則は ADR-0018 で改めた
- 日付: 2026-12-25

## 背景

SLO Lab の UI は React と TypeScript で書く。型で守りたい約束が 3 つある。型アサーションでごまかさない。分岐は網羅する。副作用のないディレクトリに副作用を持ち込まない。

2026-12-25 時点で TypeScript の最新は 7.1.2 である。型情報を使う lint の標準である typescript-eslint 8.77.0 は、対応する TypeScript を 6.1.0 未満としている。

## 決定

### 道具と版

| 目的 | 道具 | 版 |
| --- | --- | --- |
| 型検査 | TypeScript | 6.0.3 に固定する |
| lint | ESLint と typescript-eslint | 10.17.0 と 8.77.0 |
| テストの書き方の lint | `@vitest/eslint-plugin` | 1.6.29 |
| React の hook の lint | `eslint-plugin-react-hooks` | 7.1.1 |
| 整形 | Prettier | 3.10.3 |
| 依存の向き | dependency-cruiser | 18.9.1 |
| パッケージ管理 | pnpm | 12 系 |

TypeScript を 7 系に上げるのは、typescript-eslint が 7 系を対応範囲に入れたあとにする。それまで Dependabot には TypeScript のメジャー更新を無視させる。

### tsconfig

`strict`、`noUncheckedIndexedAccess`、`exactOptionalPropertyTypes`、`verbatimModuleSyntax` を有効にする。

### ESLint の規則

typescript-eslint の `strictTypeChecked` を土台にし、次を足す。

| 規則 | 設定 | 止めるもの |
| --- | --- | --- |
| `@typescript-eslint/consistent-type-assertions` | `assertionStyle: "never"` | `as` による型の読み替え |
| `@typescript-eslint/switch-exhaustiveness-check` | エラー | 分岐の漏れ |
| `no-restricted-syntax` (`src/domain` だけ) | `ThrowStatement`、`new Date()` | コアの中の例外と時計 |
| `no-restricted-properties` (`src/domain` だけ) | `Math.random`、`Date.now` | コアの中の乱数と時計 |

JSON を型に読み替える `engine` の 1 か所だけは、理由を書いた注釈つきで `consistent-type-assertions` を止める。

### 依存の向き

`dependency-cruiser` の `forbidden` に、ディレクトリごとの import の規則と循環の禁止を書く。規則の中身は ADR-0003 の表である。

### アクセシビリティ

lint では調べない。ビルドした画面を Playwright で開き、`@axe-core/playwright` で調べる。

## 理由

- 型アサーションの全面禁止と分岐の網羅は、typescript-eslint の規則が最も実績がある。
- 依存の向きは専用の道具に任せる。循環と、ディレクトリをまたぐ規則を 1 つの設定で書ける。
- 整形と lint を別の道具にすると、整形の好みが lint の規則に混ざらない。

## 捨てた案

- TypeScript 7 系と Biome。Biome 2.6.12 は型情報を使う規則 (`noFloatingPromises`、`useExhaustiveSwitchCases`、`noUnsafeTypeAssertion`) と import の規則 (`noRestrictedImports`、`noImportCycles`) を持つ。道具が 1 つで済む。しかし型アサーションを全面禁止する規則と `throw` を禁止する規則は、規則の一覧に見当たらなかった。規則の実力をこのプロジェクトのコードで試していない。
- TypeScript 7 系と typescript-eslint。動かない。下の「確認」を参照。
- `eslint-plugin-jsx-a11y`。最新の 6.10.2 は 2024 年の版で、対応する ESLint は 9 系までである。
- `eslint-plugin-boundaries`。ESLint の中で依存の向きを調べられる。循環の検出と図の出力は dependency-cruiser のほうが揃っている。

## 影響

- TypeScript の最新のメジャー版を使えない。型検査の速度は 7 系より遅い。このプロジェクトの規模では問題にならない見込みである。
- 開発用の依存が ESLint、Prettier、dependency-cruiser の 3 系統になる。

## 確認

実験用のフォルダに上の版を入れ、規則を守ったファイルと、わざと破ったファイルを置いて走らせた。

- 実行して確認。破ったファイルで ESLint は 9 件を報告した。内訳は、型アサーション 1 件、`throw` 1 件、`Math.random` 1 件、`Date.now` 1 件、テストの階層と題名の違反 5 件である。守ったファイルでは 0 件だった。
- 実行して確認。dependency-cruiser は向きの違反 2 件を報告した。
- 実行して確認。TypeScript を 7.1.2 に上げると、ESLint は「typescript-eslint does not support TS 7.0」と表示して止まった。6.0.3 に戻すと動いた。
- 文書で確認。Biome の規則の有無は、公式の規則一覧のページで調べた。
- 未確認。React の部品を含むコードでは走らせていない。`eslint-plugin-react-hooks` と Prettier は入れていない。
