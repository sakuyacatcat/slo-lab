# ADR-0017: web のパッケージ管理は npm にする

- 状態: 採用。ADR-0005、0007、0010、0011 が pnpm と書いた箇所を改める。ADR-0007 の `@vitest/eslint-plugin` の版も改める
- 日付: 2026-12-26

## 背景

ADR-0007 と ADR-0011 は、web のパッケージ管理に pnpm 12 を選んでいた。実際に使い始めて、3 つのことが分かった。

- pnpm の勧告が続いている。GitHub の公式の一覧では、2026-11-20 からの約 5 週間で 8 件が公開された。1 件は critical で、pnpm 12 の依存が store の外にファイルを書ける不具合だった。pnpm 12 は出たばかりの大きな書き換えである。
- pnpm 12 は、install のときに OS の名前付きロックを取る。開発に使っている sandbox はこれを止める。保存先のフォルダを変えても回避できなかった。install のたびに sandbox の外で実行することになる。
- 入れる道具は開発用の 9 つだけである。pnpm の利点である速さと容量の節約は、この規模では効かない。

もう 1 つ、版の固定で事故が起きた。ADR-0007 は `@vitest/eslint-plugin` を 1.6.29 に固定していた。この版は、版を調べた当日に公開されたものだった。pnpm は「公開から日の浅い版を入れない」規則を持つが、版を名指しで固定したため、その規則の例外を設定ファイルに自動で書いて通した。公開直後の版を、安全装置を外して入れていた。

## 決定

- web のパッケージ管理は npm にする。Node に付いてくる版を使い、別に入れない。
- `web/.npmrc` に次を書く。

| 設定 | 目的 |
| --- | --- |
| `ignore-scripts=true` | 依存の install script を実行しない |
| `min-release-age=3` | 公開から 3 日たっていない版を、新しく入れない |
| `audit=false` | install のたびに脆弱性情報を照会しない。照会は定期実行に置く (ADR-0005) |
| `fund=false` | 寄付の案内を出さない |
| `save-exact=true` | 依存を足すとき、版を範囲ではなく番号で書く |
| `engine-strict=true` | `package.json` の `engines` と Node の版が合わなければ止める |

- lockfile は `web/package-lock.json` で、commit する。CI は `npm ci` で入れる。
- 検査は `web/node_modules/.bin` の道具を直接呼ぶ。`npx` も `npm exec` も使わない。足りない道具をその場で取りに行く経路を持たない。
- `package.json` に `packageManager` を書かない。npm の版は Node の版で決まり、Node の版は `.node-version` が決める。
- `@vitest/eslint-plugin` は 1.6.28 に固定する。公開から 64 日たっている。

pnpm は、`package.json` に書いていないパッケージを import できない配置で入れる。npm の配置では import できてしまう。この守りは dependency-cruiser の規則 `outside-src-undeclared` で持つ。`src` の外への import は、`package.json` に書いたパッケージと Node の組み込みだけを許す。

## 理由

- 道具が 1 つ減る。CI で pnpm を入れる手順も、そのために固定する外部の action も要らない。
- install が sandbox の中で完結する。
- `min-release-age` は、版を名指ししても例外を作らない。公開 1 日の版を名指しで入れようとすると、npm は拒否した。

## 捨てた案

- pnpm を使い続け、修正版を追う。勧告のたびに版を上げる作業が続く。sandbox の外での install も続く。
- yarn。追加の道具が要る点は pnpm と同じである。

## 影響

- `min-release-age` は `npm ci` には効かない。lockfile にすでに書かれた版は、公開からの日数にかかわらず入る。この守りが効くのは、lockfile に版が入るときだけである。手元の `npm install` と、Dependabot 自身の待ち時間 (既定で 3 日) が関門になる。
- `node_modules` が lockfile とずれていても、検査は気づかない。道具を直接呼ぶからである。CI は直前に `npm ci` を実行するので、ずれない。手元でずれを疑うときは `npm ci` を実行する。
- ADR-0005 の `pnpm install --frozen-lockfile` は `npm ci` に、`packageManager` による固定は `.node-version` による固定に読み替える。ADR-0010 の Dependabot の対象は `npm` のままで変わらない。

## 確認

npm 11.20.0、Node 26.13.1 で確かめた。

- 文書で確認。pnpm の勧告の件数、日付、深刻度は、GitHub の `pnpm/pnpm` の security advisories の一覧で調べた。
- 実行して確認。pnpm 12.21.0 の install は sandbox の中で `ERR_PNPM_STORE_DIR_OPEN_OPERATION_LOCK` で止まった。保存先を変えても同じだった。npm の `npm ci` は sandbox の中で 172 個のパッケージを入れ、lockfile は変わらなかった。
- 実行して確認。`web/` の中で `npm config get` は、上の表の 6 つの設定をそのとおりに返した。
- 実行して確認。`min-release-age=3` のもとで、公開 1 日の `@vitest/eslint-plugin@1.6.29` の install は `ETARGET` で拒否された。公開 64 日の 1.6.28 は入った。lockfile に 1.6.29 を書いた状態の `npm ci` は、そのまま入れた。
- 実行して確認。`src/app` から、宣言していない `acorn` を import した。型検査は通り、`make web-arch` は `outside-src-undeclared` で落ちた。この規則を設定から消すと、canary の検査が規則の名前を出して落ちた。
- 実行して確認。CI の web job は、`.node-version` から Node 26.13.1 を選び、Linux の上の `npm ci` で 171 個のパッケージを入れ、6 つの検査を走らせて 17 秒で成功した。ログに出た警告は、checkout のときに git が出す案内の 1 行だけで、検査からの警告はなかった。
