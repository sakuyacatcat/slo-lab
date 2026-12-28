# SLO Lab 実装計画

> 2026-12-26 時点。[design.md](design.md) 第 2 版と [ADR](adr/README.md) 0001 から 0012 を実装に移す順番。
> この文書は計画だけである。実行は、運用者の明示的な開始の指示のあとに始める。

## 何が変わるか

空のリポジトリが、GitHub Pages で動く SLO Lab の MVP になる。Rust の workspace (7 crate)、React の UI、CI、Dependabot の設定が入る。使い捨てプロトタイプ `prototype/model_shape.py` は、同じ数字を Rust の正解データが持った時点で削除する。

## 着手前に運用者がすること

- [x] `rustup` と、`cargo-deny`、`wasm-pack`、`cargo-mutants` を入れる。入れ方は ADR-0013 にある。そのあとリポジトリの中で `rustup toolchain install` を実行する。
- [x] GitHub で、main への merge に `ci-ok` の成功を必須にする。P1 のあとに設定する。運用者が、最初の配信のあとに設定した。開発に使っている環境からは、この設定を読めない。設定の中身は確かめていない。
- [x] GitHub Pages を有効にする。P13 の前に設定する。リポジトリを public にし、配信元を GitHub Actions にした。

## PR の一覧と着地の順番

| id | 題 | 待つ相手 | レビュー待ち |
| --- | --- | --- | --- |
| P0 | `docs: design, ADRs, plan` | なし | |
| P1 | `chore(rust): workspace, lint, architecture test` | P0 | |
| P2 | `chore(web): toolchain, lint, dependency rules, canary` | P1 | |
| P3 | `feat(wasm): JSON boundary end to end` | P2 | |
| P4 | `chore(ci): Dependabot and scheduled checks` | P3 | |
| P5 | `feat(model): Spec types, parse, templates` | P3 | |
| P6 | `feat(kernel): transitions and properties` | P5 | |
| P7 | `feat(check): breadth-first checker` | P6 | |
| P8 | `feat(sim): discrete-event simulator` | P6 | |
| P9 | `feat(assess): findings and engine API` | P7、P8 | |
| P10 | `prototype(ui): layout alternatives` | P2 | 運用者が配置を選ぶ |
| P11 | `feat(ui): Web template screen` | P9、P10 | 操作を変えるので merge 前にレビュー |
| P12 | `feat(ui): batch template screen` | P11 | 同上 |
| P13 | `chore(deploy): GitHub Pages` | P11 | 公開するので開始前に確認 |
| P14 | `chore: delete throwaway prototypes` | P9、P11 | |
| P15 | `feat(ui): compare with a pinned baseline` | P12 | 運用者が比べ方を選ぶ |
| P16 | `feat(ui): more countermeasures on the screen` | P12 | |
| P17 | `feat(check): states up to processor renaming` | P7 | |
| P18 | `feat(assess): estimate availability from fault frequencies` | P9、P16 | 運用者が、判定に使うかと、頻度の単位を選ぶ |
| P19 | `feat(assess): estimate on-time runs for batch` | P18 | 運用者が、判定の使い方を選ぶ |
| P20 | `feat(assess): mix normal and peak in the estimate` | P18 | |
| P21 | `fix(assess): overload the observation cannot see` | P20 | |
| P22 | `fix(sim): batch answers found by the adversarial review` | P21 | |
| P23 | `fix(wasm): limits and misread inputs` | P22 | |
| P24 | `fix(assess): remaining wrong answers of the review` | P23 | |
| H1 | `chore(issue): forms, draft check, interview skill` | P4 | skill のコピーは運用者がする |

H1 は製品の段階の外にある。P4 のあとなら、いつ入れてもよい。P5 以降とは触るファイルが重ならない。

```
P0 ─ P1 ─ P2 ─ P3 ─┬─ P4
                   └─ P5 ─ P6 ─┬─ P7 ─┬─ P9 ─┬─ P11 ─┬─ P12
                               └─ P8 ─┘      │       ├─ P13
               P2 ─ P10 ─────────────────────┘       └─ P14
```

並行できる組は 3 つある。P4 と P5。P7 と P8。P10 と P5 から P9。それぞれ触るファイルが重ならない。

| id | 触ってよい場所 |
| --- | --- |
| P0 | `docs/`、`prototype/` |
| P1 | `Cargo.toml`、`Cargo.lock`、`rust-toolchain.toml`、`clippy.toml`、`deny.toml`、`.gitignore`、`crates/*/Cargo.toml`、`crates/*/src/lib.rs`、`crates/wasm/tests/architecture.rs`、`canary/rust/`、`Makefile`、`.github/workflows/ci.yml`、`docs/adr/`、`docs/plan.md` |
| P2 | `web/` (`src/engine`、`e2e` を除く)、`.node-version`、`.gitignore`、`Makefile`、`.github/workflows/ci.yml` の web job、`docs/adr/`、`docs/plan.md` |
| P3 | `crates/wasm/`、`Cargo.lock`、`deny.toml`、`fixtures/`、`web/src/engine/`、`web/src/generated/`、`web/src/app/`、`web/index.html`、`web/e2e/`、`web/playwright.config.ts`、`web/canary/`、`web/.dependency-cruiser.cjs`、`web/eslint.config.js`、`web/tsconfig.json`、`web/package.json`、`web/package-lock.json`、`web/.gitignore`、`.gitignore`、`Makefile`、`.github/workflows/ci.yml`、`docs/adr/`、`docs/plan.md` |
| P4 | `.github/dependabot.yml`、`.github/workflows/scheduled.yml`、`.cargo/mutants.toml`、`Makefile`、`.gitignore`、`web/vitest.setup.ts`、`web/canary/`、`docs/adr/`、`docs/plan.md` |
| P5 | `crates/model/`、`crates/template/`、`crates/wasm/src/dto/`、`web/src/generated/`、`fixtures/spec/` |
| P6 | `crates/kernel/` |
| P7 | `crates/check/`、`fixtures/check/` |
| P8 | `crates/sim/`、`fixtures/sim/` |
| P9 | `crates/assess/`、`crates/wasm/`、`crates/check/src/lib.rs`、`Cargo.lock`、`web/src/generated/`、`web/src/engine/`、`web/src/app/`、`web/e2e/`、`fixtures/assess/`、`Makefile`、`README.md`、`docs/design.md`、`docs/adr/`、`docs/plan.md` |
| P10 | `prototype/ui/`、`docs/plan.md` |
| P11 | `web/`、`crates/template/`、`crates/wasm/`、`.github/dependabot.yml`、`README.md`、`docs/adr/`、`docs/plan.md` |
| P12 | `web/`、`crates/sim/`、`crates/assess/`、`crates/template/`、`crates/model/`、`crates/wasm/`、`fixtures/`、`Makefile`、`README.md`、`docs/design.md`、`docs/adr/`、`docs/plan.md` |
| P13 | `.github/workflows/pages.yml`、`Makefile`、`web/licenses.py`、`web/vite.config.ts`、`web/playwright.config.ts`、`web/e2e/`、`web/src/ui/Screen.tsx`、`README.md`、`docs/adr/`、`docs/plan.md` |
| P14 | `prototype/` |
| P15 | `web/`、`README.md`、`docs/design.md`、`docs/adr/`、`docs/plan.md` |
| P16 | `web/`、`crates/template/`、`crates/wasm/`、`fixtures/`、`README.md`、`docs/design.md`、`docs/adr/`、`docs/plan.md` |
| P17 | `crates/kernel/`、`crates/check/`、`crates/assess/`、`crates/wasm/`、`fixtures/`、`web/`、`README.md`、`docs/design.md`、`docs/adr/`、`docs/plan.md` |
| P18 | `crates/model/`、`crates/assess/`、`crates/wasm/`、`crates/*/tests/`、`fixtures/`、`web/`、`README.md`、`docs/design.md`、`docs/adr/`、`docs/plan.md` |
| P19 | `crates/model/`、`crates/sim/`、`crates/assess/`、`crates/template/`、`crates/wasm/`、`fixtures/`、`web/`、`README.md`、`docs/design.md`、`docs/adr/`、`docs/plan.md` |
| P20 | `crates/model/`、`crates/assess/`、`crates/wasm/`、`crates/*/tests/`、`fixtures/`、`web/`、`README.md`、`docs/design.md`、`docs/adr/`、`docs/plan.md` |
| P21 | `crates/sim/`、`crates/assess/`、`crates/wasm/`、`crates/*/tests/`、`fixtures/`、`web/`、`docs/design.md`、`docs/adr/`、`docs/plan.md` |
| P22 | `crates/sim/`、`crates/assess/`、`crates/template/`、`crates/*/tests/`、`fixtures/`、`web/`、`docs/design.md`、`docs/adr/`、`docs/plan.md` |
| P23 | `crates/model/`、`crates/wasm/`、`crates/*/tests/`、`web/`、`docs/design.md`、`docs/adr/`、`docs/plan.md` |
| P24 | `crates/sim/`、`crates/assess/`、`crates/wasm/`、`crates/*/tests/`、`fixtures/`、`web/`、`docs/design.md`、`docs/adr/`、`docs/plan.md` |
| H1 | `issue/`、`.github/ISSUE_TEMPLATE/`、`.claude/skills/issue/`、`Makefile`、`.github/workflows/ci.yml` の issue job、`docs/adr/`、`docs/plan.md` |

## 検証の約束

どの PR も、単体、実物、性能の 3 つの箱がすべて埋まるまで検証済みとしない。

- 単体。テストと lint。CI の必須チェックである。
- 実物。実物の面を、決めた場面で動かし、合否の条件で判定する。
- 性能。指標、測り方、trunk で先に測った基準値、失敗とする値を書く。下の失敗とする値は初期値で、推測である。各 PR で trunk の実測を見て確定する。性能の測定は PR の本文に結果を載せる。時間の測定は実行ごとに揺れるので、CI の必須チェックにはしない。

期待値は要求から導く。正解データの数値のうち、構想メモと設計の判定表にあるものは、そのまま期待値にする。それ以外の数値は、プロトタイプの seed ごとの範囲に入ることを確かめてから、Rust の出力を正解データとして固定する。

---

## P0 `docs: design, ADRs, plan`

- [x] 待つ相手: なし
- [x] 触る場所: `docs/design.md`、`docs/adr/`、`docs/plan.md`、`prototype/model_shape.py`
- [x] 作るもの: いま未コミットの設計、ADR 12 本、計画、プロトタイプを 1 つの commit にする。commit `0288b9a` である
- [x] 見える結果: `docs/adr/README.md` から 12 本の ADR に飛べる。いまは 51 本に飛べる
- [x] 単体: `docs/` の中の相対リンクがすべて解決する。2026-12-28 に、`README.md` と `docs/` の 109 個の相対リンクを調べ、切れているものは 0 だった。続けて見る検査は、持っていない
- [x] 実物: `python3 prototype/model_shape.py` が「OK: all assertions passed」で終わる。→ プロトタイプは消した (ADR-0037)。この確認は、もう走らせられない。同じ数字は、エンジンと fixture が持つ (ADR-0050)
- [x] 性能: 指標はプロトタイプの実行時間。`time` で測る。基準は 8.4 秒。30 秒を超えたら失敗。→ プロトタイプは消したので、測る対象がない。エンジンの時間は、P9 と ADR-0038、ADR-0040、ADR-0045 で測った

## P1 `chore(rust): workspace, lint, architecture test`

- [x] 待つ相手: P0。Rust の toolchain は、`rustup` が入るまで Nix から一時的に取り出した 1.97.1 で代えた。最後の検証は 1.101.0 で行った
- [x] 作るもの: 空の 7 crate と、ADR-0003、0005、0006、0014、0015 の検査一式
- [x] 見える結果: `make rust` が通る。中身は整形、clippy、テスト、cargo-deny、canary の 5 つの検査である。CI の rust job も `make --keep-going rust` を呼ぶ (ADR-0016)
- [x] 単体: アーキテクチャテストが、workspace 内の辺、外部の crate、lint の継承、clippy の設定の場所の 4 つを確かめる
- [x] 実物 1: `slo-kernel` の `Cargo.toml` に `slo-template` への依存を足す。アーキテクチャテストが落ちれば合格。足した行は戻す
- [x] 実物 2: `canary/rust/` が、守らせる規則 41 件を 1 つずつ破る。lint の設定から 1 件を外すと、canary の検査が外した規則の名前を出して落ちる
- [x] 実物 3: `slo-kernel` に `serde` を足す。アーキテクチャテストが落ちれば合格。戻す
- [x] 実物 4: `slo-kernel` に一覧にない外部の crate を足す、lint の継承を消す、`clippy.toml` を置く。どれもアーキテクチャテストが落ちれば合格。戻す
- [x] 実物 5: GitHub の上で workflow が通り、`ci-ok` が成功する。commit `3d6d26b` の実行で、`rust` と `ci-ok` の両方が成功した
- [x] 性能: 指標は CI の rust job の所要時間。GitHub Actions の表示で測る。キャッシュなしで 5 分を超えたら失敗。commit `3d6d26b` の実行は 24 秒だった
- [x] 未確認だった点を確かめる: 日本語の識別子を持つテスト `mod` が、警告なしで通る (ADR-0009)
- [x] 未確認だった点を確かめる: 固定した Rust 1.101.0 と cargo-deny 0.22.3 で、上の検査が同じ結果になる。CI で通った。違いは 1 つあった。1.101.0 の cargo と cargo-deny は、使われていない宣言に警告を出す。使うまで宣言しない形に改めた (ADR-0015)
- [x] `ci-ok` job を作る。ほかの job がすべて成功したときだけ成功する

## P2 `chore(web): toolchain, lint, dependency rules, canary`

- [x] 待つ相手: P1
- [x] 作るもの: `web/` の骨組みと、ADR-0003、0007、0009、0017、0018 の検査一式。`Result` 型と、その 3 層のテスト 1 組を見本として置く。パッケージ管理は npm である
- [x] 見える結果: `make web` が通る。中身は整形、lint、型検査、依存の向き、テスト、canary の 6 つの検査である。`check` は `rust` と `web` を走らせる。CI の web job は `make --keep-going web` を呼ぶ (ADR-0016)
- [x] 単体: 見本のテストが 3 層の題名で表示される。fast-check の seed は固定
- [x] 実物 1: `web/canary/` が、守らせる規則を 1 つずつ破る。canary の検査は 56 件の違反を報告する。本物の設定から規則を 1 つ消すと、消した規則の名前を出して落ちる
- [x] 実物 2: canary のファイルを 1 つ直して違反を消す。canary の検査が「報告されない」で落ちれば合格。戻す
- [x] 実物 3: `web/src` に、型アサーション、`domain` から `ui` への import、宣言していないパッケージの import、`describe` の外の `it`、行内の `eslint-disable`、整形の崩れを 1 つずつ入れる。どれも対応する検査が落ちれば合格。戻す
- [x] 実物 4: GitHub の上で web job が通り、`ci-ok` が成功する。commit `44ba11e` の実行で、`web`、`rust`、`ci-ok` の 3 つが成功した
- [x] 性能: 指標は CI の web job の所要時間。キャッシュなしで 5 分を超えたら失敗。commit `44ba11e` の実行は 17 秒だった
- [x] `ci-ok` の条件に web job を足す

## P3 `feat(wasm): JSON boundary end to end`

- [x] 待つ相手: P2
- [x] 作るもの: 受け取った JSON の文字列を parse して同じ内容を返す関数 `echo` を 1 つ。Rust から Wasm、Worker、画面まで通す。判断は ADR-0019 にある
- [x] 見える結果: ビルドした画面を開くと、Worker ごしに Wasm が返した文字列が表示される
- [x] 単体: `fixtures/echo/` の入力と期待する出力を、Rust のネイティブのテストと、実物の Wasm を読み込んだ Vitest の両方が読み、どちらも一致する
- [x] 単体: `ts-rs` が型を書き出す。`make web-gen` が作り直して `web/src/generated` と比べ、違えば落とす
- [x] 実物 1: Playwright が `vite build` の出力を `vite preview` で開き、表示された文字列が fixture の期待値と等しいことを確かめる
- [x] 実物 2: Rust の型を変えて、生成した型を作り直さない。`make web-gen` が落ちれば合格。戻す
- [x] 実物 3: `echo` の出力を変える、Worker が別の文字列を返す、`ui` から Wasm を import する、`engine` に型アサーションを書く、fixture を 1 つ欠けさせる。どれも対応する検査が落ちれば合格。戻す
- [x] 性能: 指標は Wasm の gzip 後の大きさ。`gzip -c | wc -c` で測る。100 kB を超えたら失敗。52,149 バイトだった
- [x] 未確認だった点を確かめる: newtype が branded type として出力される (ADR-0004)。`wasm-pack` の出力を Vite がプラグインなしで読む (ADR-0011)
- [x] 実物 4: GitHub の上で `rust`、`web`、`e2e` の 3 つの job が通り、`ci-ok` が成功する。最初の実行で通った。画面のテストは Chromium の通常の起動で通った
- [x] 未確認だった点を確かめる: Linux の上で wasm-pack が `wasm-bindgen` の CLI をどう用意するかと、その所要時間。ソースからコンパイルし、約 2 分かかった。CI で cache するようにした。cache が当たると `web` は 77 秒、`e2e` は 66 秒である

## P4 `chore(ci): Dependabot and scheduled checks`

- [x] 待つ相手: P3
- [x] 作るもの: `dependabot.yml` と、週 1 回の定期実行。判断は ADR-0020 にある
- [x] 単体: `make scheduled-pbt`、`make scheduled-rust-mutants`、`make scheduled-web-audit` が通る。`make scheduled-rust-advisories` は sandbox の外で通る。`make check` は定期実行の検査を走らせない
- [x] 実物 1: Rust のテストを弱めると、変異テストが見逃した変異を出して落ちる。固定の seed を消すと canary が落ちる。偽の性質を書くと seed が出る。戻す
- [x] 実物 2: `wasm-bindgen` の版を 1 つ前に下げたプルリクエストを手で作る。CI の 4 つの job は、人の手を入れずに全部成功した。wasm-pack が対応する CLI を自分でビルドした。結果を記録して閉じた
- [x] 実物 3: GitHub の上で、この workflow がプルリクエストから走って通る。commit `1071ea9` の実行で成功した
- [x] 性能: 指標は定期実行の所要時間。30 分を超えたら失敗。commit `1071ea9` の実行は 50 秒だった
- [x] merge のあとに確かめる: Dependabot が 4 つの対象を認識する。`cargo`、`npm`、`github_actions`、`rust_toolchain` の確認が走って成功した。プルリクエストは 0 本だった。npm は公開から 3 日たたない版を 1 つ除外し、TypeScript はメジャー更新を無視し、残りは最新だった
- [x] merge のあとに確かめる: 定期実行を手動で起動できる。`fail` を付けて起動すると issue が立つ。main の上の起動は 49 秒で成功した。`fail` を付けた起動は issue #7 を作り、2 回目は同じ issue にコメントを足した
- [x] 自動マージは設定しない。運用者が決める
- [x] TypeScript の変異テスト (StrykerJS) は入れない。理由は ADR-0020 にある

## H1 `chore(issue): forms, draft check, interview skill`

- [x] 待つ相手: P4
- [x] 作るもの: 定義の表 `issue/kinds.json`、道具 `issue/tool.py`、生成した issue forms、canary、聞き取りの skill。判断は ADR-0021 にある
- [x] 見える結果: エージェントに issue の登録を頼むと、足りない必須の項目だけを聞かれ、下書きを見せられ、承認すると issue ができる。issue #14 で通した
- [x] 単体: `make issue` が通る。`make check` と CI の `issue` job に入り、`ci-ok` が待つ。CI の `issue` job は 6 秒で成功した
- [x] 単体: canary が、表の壊し方 17 通り、下書きの壊し方 25 通り、`create` の壊し方 3 通りをすべて報告する。正しい下書きの例 6 件が、決めた本文になる
- [x] 単体: `.github/ISSUE_TEMPLATE/` を手で 1 行変えると、`issue-forms` が落ちる
- [x] 単体: 関数型コアに触る `feature` と `bug` は、事前条件、不変条件、事後条件がないと検査を通らない。触らないものは、なくても通る
- [x] 実物 1: 必須の項目を 1 つ欠いた下書きで `create` を呼ぶ。issue はできず、誤りが項目の名前つきで出れば合格。偽の `gh` で確かめた。`gh` は 1 回も呼ばれなかった
- [x] 実物 2: 実在の 1 件 (64 ビットの整数を境界でどう渡すか) を skill で登録する。同じ下書きでもう 1 回 `create` を呼び、`same-title` で失敗すれば合格。issue #14 を登録した。選択肢が 1 つだったので検査が止め、種類は「調べる問い」に変わった。2 回目は `same-title` で失敗した
- [x] 性能: 指標は `make issue` の所要時間。10 秒を超えたら失敗。3 回測って 3.1 秒だった
- [x] 運用者がすること: skill を `.claude/skills/issue/` にコピーする
- [x] 運用者がすること: `gh issue create` を禁じる設定を足すかを決める。足さないと決めた
- [x] ラベル `decision`、`task`、`feature`、`investigation`、`check-gap` をリポジトリに作る。説明は表の種類の説明にした。表が名前を挙げるラベルは 6 つともある
- [x] merge のあとに確かめる: 画面の issue の新規作成に 6 つの form が出て、誤りの表示がない。1 回目は 3 つしか出なかった。名前が 2 文字の 3 つを GitHub が弾いた。名前を直し、`short-name` の検査を足した。直した 3 つは、ブランチの上のファイルの画面で form として表示された。直した版が main に入ったあと、新規作成の画面に 6 つが並んだ
- [x] merge のあとに確かめる: 画面から 1 件作り、本文が道具の組み立てる形と一致する。issue #12 を作って比べ、閉じた。違いは末尾の改行 1 つだけだった。道具を合わせ、画面の本文を canary に保存した
- [x] ADR-0016 の状態に、領域 `issue` を足したことを書く

## P5 `feat(model): Spec types, parse, templates`

- [x] 待つ相手: P3
- [x] 作るもの: design.md の「型」の節の全部。値の型、`Spec`、検証エラー、`web()` と `batch()`、境界の型と parse
- [x] 先に決める: 64 ビットの整数を境界でどう渡すか。境界の整数は `u32` までにする。issue #14 で調べ、ADR-0022 で決めた
- [x] 単体: 生成した TypeScript の型に `bigint` が出たら、lint が落ちる。canary に 1 件足す (ADR-0022)。web の canary は 68 件になった
- [x] 単体: 境界の型を置く Rust のコードに 64 ビットの整数と `usize` が出たら、検査が落ちる (ADR-0022)。検査を足す前は、`usize` を置いても全部の検査が通った
- [x] 単体: 到着しうる件数と `max_attempts` の積が `u32` の最大値を超える `Spec` は、値の型の受理範囲か parse で拒否する (ADR-0022)
- [x] 見える結果: 不正な `Spec` の JSON を渡すと、誤りが項目の場所つきで全部返る。負の数や小数の個数も、場所つきで返るようになった
- [x] 不具合: 数の項目に負の数、小数、`u32` を超える数を書くと、「形が違う」だけが返り、ほかの誤りも隠れる。検証前の形で数を `f64` で持ち、検証が場所つきで断るようにする (ADR-0023)。直した
- [x] 先に決める: 知らない項目を断るか。今は黙って捨てる (ADR-0023)。→ 断ると決めた。場所つきで、検証の誤りと一緒に返す (ADR-0047)
- [x] 先に決める: Wasm の大きさ。gzip 後 103,187 バイトで、P3 の上限 100 kB を超えた。次の上限は P9 の 500 kB である (ADR-0023)。→ 上限は gzip 後 500 kB のままにし、`make web-size` で守ると決めた (ADR-0051)。いまは 221,535 バイトである
- [x] 単体: 値の型ごとに、境界値と同値分割の例示テスト。受理範囲の性質テスト
- [x] 単体: JSON の往復の性質テスト
- [x] 単体: 型の取り違えがコンパイルで止まることを doctest の `compile_fail` で確かめる。`Seconds` を `Rate` の引数に渡す、など
- [x] 単体: `batch()` は、checkpoint なしでも Item の数を Worker の数以上にする。checkpoint の間隔が Worker 1 台の担当分を超える入力は誤りとして返す
- [x] 単体: `Scenario` の障害が `FaultBounds` を超える `Spec` は parse で拒否する
- [x] 実物: 画面の開発者ツールから、誤りを 3 つ含む JSON を Worker に渡す。3 つとも返れば合格。URL の `#spec=` に JSON を置き、ビルドした画面を Playwright で開いた。3 つとも表示された
- [x] 性能: 指標は既定の Web の `Spec` の parse 時間。release ビルドで 1,000 回の平均を測る。1 ms を超えたら失敗。1 回あたり 4.0 から 4.4 マイクロ秒だった
- [x] 変異テスト: `slo-model` と `slo-template` で、除外リストにない生き残りが 0

## P6 `feat(kernel): transitions and properties`

- [x] 待つ相手: P5
- [x] 作るもの: `State`、`Action` 9 種、`guard`、`apply`、3 つの性質の述語
- [x] 見える結果: 手順を 1 手ずつ適用して、状態と性質の真偽を読める
- [x] 単体: `guard` は `Action` ごとにデシジョンテーブルで、`apply` は状態遷移で例示テストを書く
- [x] 単体: 性質テスト。`guard` が通る手だけを無作為に並べても、attempt 数は `max_attempts` を超えない。結末は一度決まったら変わらない
- [x] 単体: design.md の判定表の反例 10 本を 1 手ずつ適用する。全手が `guard` を通り、最後の状態で該当する述語が偽になる。10 本あった。最後の 1 本は 2 つの性質を破る
- [x] 実物: 該当なし。kernel は単独では外に出ない。P7 の実物で代える
- [x] 性能: 指標は `apply` 1 回の時間。release ビルドで 100 万回の平均。1 µs を超えたら失敗。10 から 23 ナノ秒だった
- [x] 変異テスト: 生き残り 0。104 個を試し、見逃しは 0 だった
- [x] 単体: 到達できる状態の数が、12 通りの構成でプロトタイプと一致する (ADR-0024)

## P7 `feat(check): breadth-first checker`

- [x] 待つ相手: P6
- [x] 作るもの: 幅優先探索、最短の反例、障害の辺を通らない `EF`
- [x] 見える結果: 構成を渡すと、性質ごとに `Holds` か、最短の反例つきの `Violated` か、`LimitReached` が返る
- [x] 単体: design.md の判定表の 9 構成を `fixtures/check/` に置く。判定と反例の手数が一致する
- [x] 単体: 性質テスト。反例を再生すると違反の状態に着く。障害の上限を増やしても違反は消えない
- [x] 単体: 小さい範囲で、素朴な全探索の参照実装と判定が一致する
- [x] 単体: 状態数の上限を小さくして走らせる。違反のない構成は `LimitReached` を返し、`Holds` を返さない。上限より手前に違反がある構成は `Violated` を返す (ADR-0022)
- [x] 先に決める: 状態数の上限の値。1 状態あたりのメモリと時間を測り、ブラウザの中で終わる値にする (ADR-0022)。100,000 状態にした。重い構成でも 1 秒以内に答え、約 70 MB を使う (ADR-0025)
- [x] 単体: Item 1 個と 2 個の判定が、432 構成で一致する。元の 432 の組は残っていなかった。ちょうど 432 になる組を作り、全部一致した
- [x] 実物: Vitest から実物の Wasm に「retry あり、冪等なし」を渡す。`NoDuplicateEffect` の反例が 6 手で返れば合格。dispatch、dispatch、start、effect、start、effect の 6 手が返った
- [x] 性能: 指標は既定の Web の `Spec` の検査時間と状態数。release ビルドで測る。200 ms を超えたら失敗。状態数は記録する。1.0 ミリ秒で、276、276、63 状態だった
- [x] 変異テスト: 生き残り 0。`slo-check` と `slo-wasm` で 88 個を試し、見逃しは 0 だった
- [x] 不具合: 処理役の数が多いと、上限に届くまでの時間が延びる。1,000 台で約 1 秒、10,000 台で約 10 秒である。値の型は 1,000,000 台まで受け入れる。処理役の数の上限を下げるか、仕事量に上限を置く (ADR-0025)。直した。状態の数と処理役の数の積を 200 万までにした。10,000 台で 18 秒かかっていた所見が、0.8 秒になった (ADR-0038)
- [x] 先に決める: 「Item は 1 個」という数を、境界から `slo-check` に移す。P9 で所見を作るときに扱う (ADR-0025)。`slo-check` の定数 `ITEMS` にした (ADR-0028)

## P8 `feat(sim): discrete-event simulator`

- [x] 待つ相手: P6
- [x] 作るもの: 乱数生成器、分布、離散イベントの driver、場面の実行。集計は kernel の `State` から読む
- [x] 単体: `Open` の 1 回の実行は 3,600 秒以下で、到着させる件数は到着率の上限と実行の長さの上限の積までである (ADR-0023)
- [x] 先に決める: 場面の数と `Sweep` の点の数の、仕事量としての上限 (ADR-0023)。場面は 8 個まで、1 つの場面の `Sweep` の組は 64 まで、batch の全場面で届ける回数は 600 万回までにした (ADR-0038)
- [x] 先に決める: 新しい attempt の番号を simulator が自分で数えるか、`State` から読むか (ADR-0024)。simulator が `Dispatch` を数える (ADR-0026)
- [x] 見える結果: 場面と seed を渡すと、成功、あきらめ、重複、欠損、完了時刻、閾値以内の割合、仮定が破れた回数が返る
- [x] 単体: 乱数生成器は既知の出力列と一致する
- [x] 単体: 構想メモの値。App 1 台停止で成功率 100%。batch は 3 時間 35 分。checkpoint なしでも 3 時間 35 分
- [x] 単体: 待ち行列理論の閉じた式 (M/M/c) と p50、p99 が合う
- [x] 単体: 性質テスト。同じ入力と seed で出力が一致する。到着の件数は成功、あきらめ、未決の和に等しい
- [x] 単体: `fixtures/sim/` の同じ入力を、ネイティブと Wasm に通して、出力のバイト列が一致する。6 つの fixture が一致した
- [x] 単体: design.md の batch の表。checkpoint ありは最悪 5 時間 02 分。checkpoint なしは期限を超える。冪等なしは重複が出る。effect の前に ack は欠損が出る
- [x] 実物: Vitest から実物の Wasm に、Store が 1 台の構成と Store の障害を渡す。上限の 600 秒まで走り、「回復しない」と答え、成功した件数は障害の前に着いた分 (12,000 件の前後 548 件以内) である。最初は「成功率が 45% から 55% なら合格」と書いていた。これは 120 秒だけ走らせたときの数字で、上限まで走らせる境界では成り立たない
- [x] 性能: 指標は Web の既定の 6 場面を回復まで走らせる時間。release ビルドで測る。プロトタイプの 8 秒を基準とする。5 秒を超えたら失敗。設計の既定の構成で 0.61 秒だった
- [x] 変異テスト: 生き残り 0。`slo-sim` は 205 個、境界の変更分は 77 個を試し、見逃しは 0 だった (実装した担当の計測)
- [x] 未確認だった点を確かめる: `libm` と自前の乱数で、ネイティブと Wasm が一致する (ADR-0005)。この機械の上で一致した (ADR-0026)
- [x] 不具合: 受理される中でいちばん重い `Spec` (10,000 件/秒、retry 10 回、失われる Store 1 台) は、Wasm を約 3.2 GiB で異常終了させる。仕事量に上限を置く (ADR-0026)。直した。1 回の実行が届ける回数を 60 万回までにした。同じ構成は、実物の Wasm で 6.2 秒、238 MB で答える。件数の上限で止まった場面は「打ち切った」と答え、判定しない (ADR-0038)

## P9 `feat(assess): findings and engine API`

- [x] 待つ相手: P7、P8
- [x] 作るもの: `Finding`、`IncidentAllowance`、回復の判定、`Sweep`、仮定の `Tested`。`simulate`、`check`、`assess` を Wasm から公開する。判断は ADR-0028 にある
- [x] 先に決める: 「回復した」を所見にするとき、障害なしの実行の失敗 (`baseline_failures`) をどう読むか (ADR-0026)。回復より先に読む。予算を超えていれば、回復したかどうかは読まない (ADR-0028)
- [x] 先に決める: seed をいくつ走らせるか。1 つにした。2 つ目は 3 秒の予算に入らない (ADR-0028)
- [x] 見える結果: `Spec` を渡すと、要求ごとの `Finding` の列が返る。URL の `#spec=` に `seed=` を足すと、画面が所見を表示する
- [x] 単体: design.md の Availability の表。5 つの場面が `AtMost`、`Unlimited`、`DoesNotRecover`、`BaselineOverBudget` に分かれる。DB failover は 5 回まで。retry なしは seed によって 24 回か 25 回になる
- [x] 単体: visibility timeout が処理時間より短い構成で、構造の `Finding` の仮定が `Broken` になり、Completion が NotMet になる。仮定は 4 回破れた
- [x] 単体: Latency は、成功率 1.2% の場面で NotMet になる
- [x] 単体: 性質テスト。simulator が安全性の違反を観測した構成は、checker でも違反になる
- [x] 単体: JSON に無限大と NaN が出ない。処理能力だけが無限大になりえた。`f64` の最大値に丸める
- [x] 実物: 画面の開発者ツールから既定の Web の `Spec` を渡す。返った `Finding` の列に、根拠が空のものが 1 つもなければ合格。URL に `Spec` と seed を置き、ビルドした画面を Playwright で開いた。6 つの所見が返り、どれも根拠を持つ
- [x] 性能: 指標は、ブラウザの Worker で既定の Web の `Spec` を `assess` する時間と、Wasm の gzip 後の大きさ。Playwright で測る。3 秒、500 kB を超えたら失敗。1.60 から 1.88 秒と、176,035 バイトだった
- [x] 変異テスト: 生き残り 0。`slo-assess` は 89 個を試し、見逃しは 0 だった
- [x] 先に決める: 既定の Web の構成は、処理能力、Availability、Latency が NotMet になる。ピークの既定値が処理能力と同じ 450 req/s だからである。テンプレートの既定値か判定の決まりを見直すかを、P11 の前に運用者が決める (ADR-0028)。運用者が両方を決めた。Latency は障害のない場面だけで判定する (ADR-0030)。既定の Web はピーク 300 req/s、App 5 台にする (ADR-0031)。既定の構成は、6 つの要求をすべて満たすようになった
- [x] 先に決める: `Sweep` の最悪の障害時刻を、simulator の結果に足す。P12 の「最悪の障害時刻が示される」に要る (ADR-0028)。→ 足した (ADR-0034)。結果の `worst_fault_times` にあり、画面にも出る

## P10 `prototype(ui): layout alternatives`

- [x] 待つ相手: P2
- [x] 作るもの: Cloudscape を使った使い捨ての HTML。配置を 2 から 3 案、切り替えボタンの裏に並べる。データは手書きの `Finding` の JSON。3 案を `prototype/ui/` に置いた。データは手書きではなく、既定の Web の構成で対策を変えた 6 通りを、実物の Wasm に `assess` させた応答にした
- [x] 見える結果: 1 つのページで配置を切り替えて比べられる
- [x] 単体: 該当なし。使い捨てである
- [x] 実物: 各案のスクリーンショットを撮り、対策を 1 つ切り替える操作を各案で動かす。`npm run shoot` が、案ごとに冪等を外して 6 手の反例を開き、送信回数を 3 回にして「回復しない」を開く。3 案とも通った。スクリーンショットは 9 枚で、リポジトリには入れていない
- [x] 性能: 該当なし
- [x] 未確認だった点を確かめる: Cloudscape の部品を、ブラウザで実際に描いて操作できる (ADR-0012)。React 19.3.1 と `@cloudscape-design/components` 3.0.1442 で、19 種類の部品を描いて操作した。ビルドした大きさは、JavaScript が gzip 後 296 kB、CSS が gzip 後 244 kB だった
- [x] レビュー待ち: 運用者が配置を 1 つ選ぶ。案 A (左に構成、右に要求。行を開くと、その場に根拠が出る) を選んだ。P11 はこの配置で作る。選んだ理由は、画面への要求である。構成のパラメータ、そのときの構成の概要、評価の結果が、一目で見えること
- [x] レビュー待ち: Cloudscape の見た目が合うかを、運用者が答える。合わなければ、ADR-0012 を置き換える。このまま使うと決めた
- [x] 先に決める: 場面ごとの判定を、所見に持たせる。今は持たないので、プロトタイプがエンジンの決まりを書き直している。P11 の前に境界に足す。足した。プロトタイプの書き直した決まりは消した (ADR-0029)
- [x] 先に決める: 何を「直前との違い」として見せるか。検査が訪れた状態の数が変わるだけで、根拠が変わったことになる。P11 で決める。判定が変わったか、場面の答えが変わった要求にだけ印を付ける。数だけが変わった要求には付けない (ADR-0032)

## P11 `feat(ui): Web template screen`

- [x] 待つ相手: P9、P10
- [x] 作るもの: Web テンプレートの入力、`Finding` の一覧、根拠の表示、URL での共有。判断は ADR-0032 にある
- [x] 先に決める: `web/src/domain` に変異テストを入れるか。StrykerJS の依存の脆弱性が直っているかを `npm audit` で確かめてから決める (ADR-0020)。入れない。StrykerJS 10.2.0 の依存に、中程度の脆弱性が 5 件ある。代わりに、1 か所ずつ壊して検査が落ちることを確かめた (ADR-0032)
- [x] 先に決める: 既定の構成を、画面がどこから読むか。エンジンの入口 `defaultWebSpec` が返す。既定の値を TypeScript に書かない
- [x] 見える結果: 冪等性の切り替えを外すと、二重書き込み禁止が NotMet になり、反例の手順が開ける
- [x] 見える結果: 構成のパラメータ、そのときの構成の概要、評価の結果が、一目で見える。P10 で運用者が決めた要求である。プロトタイプの案 A は、開いた直後はこれを満たす。根拠を開いて下に送ると、図のある左の列が画面の外に出る。幅の狭い画面では、縦に並ぶ。P11 で直す。幅 1,120 px 以上で、入力、構成図、要求の 3 列にした。入力と構成図の列は、下に送っても画面に留まる。幅 1,440、高さ 900 の画面で、3 つとも開いた直後に画面の中にある。それより狭い画面では、要求が下に回る
- [x] 先に決める: 「構成の概要」に何を出すか。構成図にする。運用者が決めた。プロトタイプに、client、LB、App、DB の図を足して確かめた。案 A は、幅 1,440、高さ 1,100 の画面で、入力、図、6 つの要求が 1 画面に収まる
- [x] 単体: `src/domain` の表示用の変換を 3 層のテストと性質テストで確かめる。変異テストは生き残り 0。変異テストは入れなかった。`domain` と store を 1 か所ずつ壊した 9 通りと、部品を壊した 7 通りは、どれも検査が落ちた
- [x] 実物 1: Playwright で、冪等を外す。「二重書き込み禁止」の行が NotMet になり、開くと 6 手の手順が出れば合格
- [x] 実物 2: retry を 3 回にする。Availability の行に「回復しない」が出れば合格。送信回数を 3 回にすると、ピークの DB の障害の場面が「600 秒観測しても回復しない」になる
- [x] 実物 3: URL を別のタブで開く。同じ入力と同じ `Finding` が出れば合格
- [x] 実物 4: axe の違反が 0。スクリーンショットが基準と一致する。axe は CI でも通った。文字を含めたスクリーンショットは、CI で 1,189 画素ずれて落ちた。文字を透明にして、枠、線、色、配置を比べる形にした (ADR-0032)。commit `a622694` の CI で一致した
- [x] 性能: 指標は、入力を変えてから `Finding` が描き替わるまでの時間。Playwright で 20 回測り、95 パーセンタイルを採る。3 秒を超えたら失敗。1.87 秒だった
- [x] 未確認だった点を確かめる: `.tsx` と React の部品を含むコードに、lint と依存の規則が当たる (ADR-0018)。canary を 3 件足し、71 件になった
- [x] レビュー待ち: 操作を変えるので、merge の前に運用者が見る。運用者が merge を認めた
- [x] 画面が呼ばなくなった `echo` を、エンジンから消す (ADR-0019、ADR-0032)。消した (ADR-0039)

## P12 `feat(ui): batch template screen`

- [x] 待つ相手: P11
- [x] 作るもの: batch テンプレートの入力と、完了時刻の表示。入力は、テンプレートの言葉で書き、URL の `#batch=` に置く (ADR-0036)。画面の「構成」の見出しで、Web と batch を切り替える
- [x] 見える結果: checkpoint を外すと、Completion が NotMet になり、最悪の障害時刻が示される。シミュレーターが、完了がいちばん遅くなった障害の時刻を返すようにした (ADR-0034)。画面は「06:58:53 に完了。いちばん遅くなる障害の時刻は 00:41:34 (同じ遅さなら早いほう)」と出す
- [x] 単体: P11 と同じ規則。Vitest は 173 件。`domain` と store を 1 か所ずつ壊した 24 通りは、どれも落ちた。Rust は 415 件。cargo-mutants は、変更した 7 つのファイルの 166 通りで、見逃しが 0 件
- [x] 実物 1: checkpoint を外す。Completion が NotMet になれば合格。なった
- [x] 実物 2: 冪等を外す。重複の件数が 1 以上で表示されれば合格。「重複 1 件」と出た。件数は所見に載せるが、判定には使わない (ADR-0035)
- [x] 実物 3: axe の違反が 0。スクリーンショットが基準と一致する。手元では、どちらも通った。スクリーンショットが CI の機械で一致することは、プルリクエストの CI で確かめる。commit `d16868f` の CI で、Web と batch の 2 枚とも一致した
- [x] 性能: P11 と同じ指標と値。入力を変えてから所見が描き直されるまで、冪等の切り替え 20 回で、中央値 0.83 秒、95% 点 0.85 秒、最大 0.86 秒。予算は 3 秒
- [x] レビュー待ち: merge の前に運用者が見る。運用者が merge を認めた
- [x] 公開の URL で batch の画面を開いて確かめる。commit `2d732d5` の配信で、`verify` の 4 件がすべて通った。batch のテストも入っている。main に入れたあとの配信 (commit `3b0d1d2`) は、`build`、`deploy`、`verify` とも成功した。そのときの `verify` は、Web の画面だけを開いた。`verify` に batch のテストを足した。公開の URL では、それを main に入れたあとの配信で確かめる

## P13 `chore(deploy): GitHub Pages`

- [x] 待つ相手: P11、GitHub Pages の有効化
- [x] 作るもの: main への merge で Pages に配信する workflow。判断は ADR-0033 にある
- [x] 先に決める: Vite の base の指定。今は `/` でビルドしている (ADR-0019)。`./` にした。ファイルは互いを相対パスで指し、置き場所の名前をどこにも書かない
- [x] 配る Wasm に入っている外部の crate (`libm`、`serde` など) のライセンスの表示を用意する (ADR-0026)。`web/licenses.py` が、npm の 44 個と Rust の 24 個のライセンスを 1 つのファイルにする。画面の「ライセンス」から開ける
- [x] 見える結果: 公開の URL で SLO Lab が開く。main に入れたあとの最初の配信で確かめる。`https://sakuyacatcat.github.io/slo-lab/` に配られた。commit `421ff0f` の実行で、`build`、`deploy`、`verify` の 3 つの job が成功した。始まってから終わるまで 1 分 36 秒だった
- [x] 単体: workflow の構文検査。actionlint 1.7.12 は、3 つの workflow に指摘を出さなかった。`needs` を存在しない job の名前に変えると、指摘を出した
- [x] 実物: 公開の URL に対して、P11 の実物 1 を走らせる。workflow の `verify` job が、配信のたびに走らせる。手元では、サブパスの下に置いた同じファイルで通った。公開の URL では、最初の配信で確かめる。公開の URL で通った
- [x] 性能: 指標は、最初の表示までに転送する量。Playwright で測る。2 MB を超えたら失敗。`verify` job が測る。gzip をかけた大きさの合計は約 694 kB である。公開の URL での実測は、最初の配信で確かめる。公開の URL で、2 MB 以下の検査が通った。テストは合否だけを出すので、実測のバイト数は記録に残っていない
- [x] レビュー待ち: 外に公開する。開始の前に運用者が確認する。運用者がリポジトリを public にし、Pages を有効にした

## P14 `chore: delete throwaway prototypes`

- [x] 待つ相手: P9、P11
- [x] 作るもの: `prototype/` の削除と、design.md の参照の付け替え。判断は ADR-0037 にある
- [x] 見える結果: 設計の数字の出どころが `fixtures/` と Rust のテストになる。design.md に「数字の出どころ」の表を置いた
- [x] 単体: `docs/` に `prototype/` への参照が残っていない。設計、構想メモ、README には残っていない。ADR と、この計画の済んだ段階には残る。書いた時点の記録なので、書き換えない (ADR-0037)
- [x] 実物: design.md の各表の数字を、対応する fixture の名前で引ける。P14 のときは、すべては満たさなかった。そのあと、設計の表をエンジンの数字に書き換え、表の構成の fixture を 16 個足して、満たした (ADR-0050)。構想メモの「消費 46.3%、残り 11.60 分」は、エンジンが出さない値として、表から外した
- [x] 性能: 該当なし

## P15 `feat(ui): compare with a pinned baseline`

MVP の計画 (P0 から P14) のあとに足した段階である。構想メモの 6 章「アーキテクチャの選択肢を比較する」にあたる。

- [x] 待つ相手: P12
- [x] 先に決める: 比べ方の形。基準を固定して比べる、左右に並べる、表を別に出す、の 3 つを運用者に示した。運用者が、基準を固定する形を選んだ (ADR-0041)
- [x] 作るもの: 「いまの構成を基準にする」と「基準を外す」。要求ごとの基準といまの判定、基準との違いの印、入力の下の基準の値、基準の根拠。URL の `&base=` と `&basebatch=`。エンジンは変えない
- [x] 見える結果: 基準のあと対策をいくつ変えても、基準と違う要求と、変えた入力が分かる。URL を渡すと、同じ比較を開ける
- [x] 単体: P11 と同じ規則。Vitest は 189 件。`domain` と store を 1 か所ずつ壊した 17 通りは、どれも落ちた
- [x] 実物 1: 基準のあと送信回数を 3 回にし、2 回に戻す。Availability だけに基準との違いが出て、戻すと消えれば合格。合格した
- [x] 実物 2: 基準と違う構成の URL を、別のページで開く。同じ違いの印と、同じ基準の値が出れば合格。合格した
- [x] 実物 3: axe の違反が 0。スクリーンショットが基準と一致する。手元では、どちらも通った。見出しにボタンが増えたので、スクリーンショットの基準を 2 枚作り直した。CI の機械で一致することは、プルリクエストの CI で確かめる。commit `72e8b65` の CI で、2 枚とも一致した
- [x] 性能: P11 と同じ指標と値。比べているあいだの描き直しは、中央値 0.88 秒、最大 0.89 秒。基準のある URL を開いてから、基準との違いが出るまで 1.5 秒
- [x] レビュー待ち: 操作を変えるので、merge の前に運用者が見る。運用者が merge を認めた
- [x] 公開の URL で比較が動くことを確かめる。配信のあとの確認 (`verify`) に、比較のテストを足した。main の `fc581c9` の配信で、5 件とも通った

## P16 `feat(ui): more countermeasures on the screen`

エンジンは扱えるのに、画面に入力欄がなかった項目を足す。3 つに分けて進める。

- [x] 待つ相手: P12
- [x] 作るもの 1: ack の順番。Web の「response の順番」と、batch の「ack の順番」の切り替え (ADR-0042)
- [x] 作るもの 2: 障害の場面。運用者は、場面を足したり消したりできる一覧を選んだ。構成の列の「場面と障害」の区画 (ADR-0044)
- [x] 作るもの 3: 処理時間の分布。Web と batch の「処理時間のばらつき」の切り替え (ADR-0043)
- [x] 見える結果 1: 返事を先に返すと、「データ消失なし」が「満たさない」に変わり、4 手の反例が出る。batch では、1 件以上の欠損も出る
- [x] 見える結果 2: 場面を足す、消す、障害の種類と時刻を変える、障害を重ねる、ができる。誤りは、その場面の下に出る
- [x] 見える結果 3: batch で処理時間をばらつかせると、処理中の Item が配り直され、timeout の仮定が 24 回破れたと出る
- [x] 単体: P11 と同じ規則。Vitest は 226 件、Rust は 465 件。1 か所ずつ壊した確認は、作るもの 1 と 3 で 15 通り、作るもの 2 で 35 通りで、どれも落ちた
- [x] 実物 1: batch で「書き込んでから ack を返す」を外す。「データ消失なし」が NotMet になり、欠損が 1 件以上で表示されれば合格。合格した
- [x] 実物 2: 項目を足す前の batch の URL を開く。読めて、切り替えが入なら合格。合格した
- [x] 実物 3: axe の違反が 0。スクリーンショットが基準と一致する。入力欄が 2 つと区画が 1 つ増えたので、基準を 2 枚、2 度作り直した。プルリクエスト #38 と #39 の CI で、どちらも一致した
- [x] レビュー待ち: 操作を変えるので、merge の前に運用者が見る。運用者は、場面の形 (一覧) を選び、merge までを任せた
- [x] 実物 4: Web の場面に停止をもう 1 つ足す。その場面の下に誤りが出て、上限を上げると所見が出れば合格。合格した
- [x] 公開の URL で場面の編集が動くことを確かめる。配信のあとの確認に、場面を 1 つ消すテストを足した。main の `b37b281` の配信で、6 件とも通った

## P17 `feat(check): states up to processor renaming`

処理役が多い構成は、検査器が打ち切って「判定できない」と答えていた。処理役の番号の付け替えで移り合う状態を、1 つにまとめて調べる (ADR-0045)。

- [x] 待つ相手: P7
- [x] 作るもの: kernel の `State::renamed`、`State::canonical`、`State::key`、`representatives`。検査器は、鍵で訪れた状態を覚え、代表の手だけを調べる。上限は、台数によらない 100,000 状態
- [x] 見える結果: 既定の Web で App を 20 台以上にしても、安全性の判定が出る。100 万台でも、5 台と同じ 222 状態を調べる
- [x] 単体: P7 と同じ規則。Rust は 485 件。答えが変わらない根拠 (規則は付け替えと交換する、性質は番号を読まない、代表、代表の手) を、処理役 3 台の 3 構成の到達できるすべての状態と、すべての並べ替えで確かめた
- [x] 実物 1: 素朴な全探索と、判定、反例の手数、まとめた状態の数を突き合わせる。726 構成で一致すれば合格。合格した
- [x] 実物 2: fixture の差分が、状態の数だけなら合格。反例の手順は変わらない。合格した
- [x] 実物 3: 画面で App を 100 台にする。安全性が 222 状態を調べて「満たす」なら合格。合格した
- [x] 性能: 指標は、実物の Wasm での検査器の時間。基準値は main の `b37b281`。既定の Web は 15.9 ms から 2.0 ms。上限まで調べる構成 (5 台、停止 5 回、10 回まで届ける) は 1,941 ms から 1,911 ms。変える前より遅い構成があれば失敗。なかった
- [x] 変異テスト: 変えた 5 つのファイルで、見逃しが 0 なら合格。125 個のうち 94 個で落ち、31 個はコンパイルできなかった。見逃しは 0 だった

## P18 `feat(assess): estimate availability from fault frequencies`

Availability は、「この障害を期間に何回まで許容できるか」だけを答えていた。障害の頻度を入れた構成では、期間の失敗を見積もって、判定に入れる (ADR-0046)。

- [x] 待つ相手: P9、P16。運用者は、見積もりを判定に使うことと、頻度の単位を年あたりにすることを選んだ
- [x] 作るもの: `Spec` の `faults_per_year`、値の型 `PerYear`、所見の `Evidence::Estimated`、Web の「場面と障害」の区画の「障害の頻度」、根拠の見積もりの表
- [x] 見える結果: 既定の Web で、頻度から見積もるを入れると、負荷ごとに、失う見込みの件数、予算のうち使う割合、可用性の見込みが出る。DB の障害を年に 150 回にすると、どの場面も「満たす」のまま、「満たさない」に変わる
- [x] 単体: P9 と同じ規則。Rust は 529 件、Vitest は 245 件
- [x] 実物 1: 手で計算できる構成で、見込みが予算ちょうどなら「満たす」、1 件多ければ「満たさない」なら合格。合格した
- [x] 実物 2: 頻度を書かない構成の所見と JSON が、変える前と同じなら合格。既定の構成の fixture は変わらなかった。合格した
- [x] 実物 3: 画面で、頻度を入れた URL を開き直す。入のままで、同じ見積もりが出れば合格。合格した
- [x] 変異テストと、1 か所ずつ壊す確認: 見逃しが 0 なら合格。変異テストは 2 個を見逃し、1 つは比較をなくし、1 つはテストを足して、0 にした。壊す確認は 21 通りのうち 1 通りを見逃し、境界のテストを足して、0 にした
- [x] 公開の URL で見積もりが出ることを確かめる。配信のあとの確認に、見積もるを入れるテストを足した。main の `f4d261f` の配信で、7 件とも通った

## P19 `feat(assess): estimate on-time runs for batch`

Completion は、最悪の場合に間に合うかだけを答えていた。目標の割合と障害の頻度を入れた batch では、1 回の実行が期限に間に合う確率を見積もって判定する (ADR-0048)。

- [x] 待つ相手: P18。運用者は、間に合う実行の割合の目標を入力欄に足し、その目標で判定することを選んだ
- [x] 作るもの: `Slo::Completion` の `on_time`、batch に書ける `faults_per_year`、シミュレーターの時刻ごとの完了、所見の `Estimate::OnTime`、batch の「場面と障害」の区画の「障害の頻度」
- [x] 見える結果: checkpoint のない既定の batch は、最悪の時刻に止まると期限を過ぎて「満たさない」である。99% の目標と、年に 12 回の停止を入れると、間に合う確率は 99.58% 以上で、「満たす」に変わる。目標を 99.9% にすると「満たさない」になる
- [x] 単体: P9 と同じ規則。Rust は 558 件、Vitest は 259 件
- [x] 実物 1: 手で計算できる構成で、確率の見積もりが目標ちょうどなら「満たす」、目標が少し上なら「満たさない」なら合格。合格した
- [x] 実物 2: 目標と頻度を書かない構成の所見が、変える前と同じなら合格。所見の fixture は変わらなかった。合格した
- [x] 実物 3: 画面で、目標と頻度を入れた URL を開き直す。入のままで、同じ判定が出れば合格。合格した
- [x] 変異テストと、1 か所ずつ壊す確認: 見逃しが 0 なら合格。変異テストは 114 個で見逃しが 0、壊す確認は 17 通りで見逃しが 0 だった

## P20 `feat(assess): mix normal and peak in the estimate`

見積もりは、「通常がずっと続く」と「ピークがずっと続く」の 2 つを別々に出していた。ピークが占める時間の割合を入れると、混ぜた 1 つの見積もりにする (ADR-0049)。

- [x] 待つ相手: P18
- [x] 作るもの: `Spec` の `peak_share`、混ぜる見積もり、見積もりの根拠の前提 (`Basis`)、Web の「障害の頻度」の「時間の割合で混ぜる」
- [x] 見える結果: 既定の Web で DB の障害を年に 150 回にすると、ピークがずっと続く見積もりは予算の 129% で「満たさない」。ピークを時間の 1 割として混ぜると、65% で「満たす」に変わる
- [x] 単体: P9 と同じ規則。Rust は 573 件、Vitest は 268 件
- [x] 実物 1: 手で計算できる構成で、混ぜた見込みが予算ちょうどなら「満たす」、少し多ければ「満たさない」なら合格。合格した
- [x] 実物 2: 割合を書かない構成の見積もりの数字が、変える前と同じなら合格。fixture の差分は、前提の書き方だけだった。合格した
- [x] 実物 3: 画面で、割合を入れた URL を開き直す。入のままで、同じ判定が出れば合格。合格した
- [x] 変異テストと、1 か所ずつ壊す確認: 見逃しが 0 なら合格。変異テストは 161 個で見逃しが 0。壊す確認は 14 通りのうち 1 通りを見逃し、batch の画面のテストに確認を足して、0 にした

## P21 `fix(assess): overload the observation cannot see`

今のエンジンに敵対レビューをかけた。Web の所見には、誤った「満たす」が見つかった。240 秒の観測では見えない過負荷と、見届けていない回復である。結果の全体は、`docs/design.md` の「2 回目の敵対レビュー」にある。判断は ADR-0052 と ADR-0053 にある。

- [x] 待つ相手: P20
- [x] 作るもの: 待ち行列の式で場面の構成を計算する `steady`、所見の `Observed::Unsteady`、処理能力の所見の比べ方、シミュレーターの「打ち切った」の広げ方、画面の文
- [x] 見える結果: 毎秒 800 件が届き、処理能力が 750 件で、client が 30 秒待つ構成は、これまで Availability が「満たす」だった。「負荷 800 件/秒が、処理能力 750 件/秒以上。待ち行列が伸び続ける」と出て、満たさない
- [x] 単体: P9 と同じ規則。Rust は 609 件、Vitest は 288 件、ブラウザのテストは 70 件
- [x] 実物 1: 手で解ける 3 つの待ち行列で、式の値が合えば合格。12 桁まで合った。合格した
- [x] 実物 2: すぐに定常になる構成で、式の値と、シミュレーターの観測が合えば合格。5 つの seed で、前後 4 ポイントに入った。合格した
- [x] 実物 3: 担当が再現した構成を、直したエンジンで走らせる。誤った「満たす」が残らなければ合格。11 の構成のどれも、「満たさない」か「判定できない」になった。合格した
- [x] 実物 4: 既定の構成と、設計の表の構成の所見が、変える前と同じなら合格。`fixtures/` の出力は、1 つも書き直していない。合格した
- [x] 変異テストと、1 か所ずつ壊す確認: 見逃しが 0 なら合格。変異テストは 341 個のうち 8 個を見逃した。テストを足し、式の 1 か所を書き直して、0 にした。壊す確認は 8 通りで見逃しが 0 だった

## P22 `fix(sim): batch answers found by the adversarial review`

敵対レビューが batch とシミュレーターで再現した、誤った答えを直す。判断は ADR-0054 から ADR-0058 にある。

- [x] 待つ相手: P21
- [x] 作るもの: `Sweep` の試す時刻、遅れる時刻の割合の数え方、完了の時刻、引き継ぎの最中の Store の障害、期限までに 2 回以上起きる障害の数え方、テンプレートの Item の分け方
- [x] 見える結果: 既定の batch で、いちばん遅くなる停止の時刻が、00:41 から、実行の始めの 00:30 になる。最悪の完了は 05:02 から 05:08 になる。期限を 05:05 にすると、これまでは「満たす」で、いまは「満たさない」である
- [x] 単体: P9 と同じ規則。Rust は 617 件、Vitest は 291 件、ブラウザのテストは 70 件
- [x] 実物 1: 担当が再現した構成を、直したエンジンで走らせる。誤った「満たす」が残らなければ合格。期限 05:05 の既定の batch、書き込みの前に ack を返す batch、引き継ぎの最中の 2 回目の障害、期限に間に合う確率の 3 つの構成は、どれも「満たさない」になった。**障害を 2 つ重ねた場面の 1 つは、「満たす」のまま残った。** `Sweep` が、やり直しの最中の時刻を試さないからである (ADR-0054)。合格としない
- [x] 実物 2: 手で計算できる構成で、確率の見積もりが目標ちょうどなら「満たす」、少し上なら「満たさない」なら合格。合格した
- [x] 実物 3: 間隔が担当分を割り切らない batch の仕事の量が、全量と等しければ合格。性質テストで確かめた。合格した
- [x] 変異テスト: 見逃しが 0 なら合格。変えた 4 つのファイルの 182 個のうち、1 個を見逃した。`Sweep` の終わりの時刻を特別に扱う分岐である。分岐のない計算に書き直して、0 にした

## P23 `fix(wasm): limits and misread inputs`

敵対レビューが入力の境界で再現した問題を直す。検証を通るのに答えが返らない入力と、書いたとおりには読んでいない入力である。判断は ADR-0059 にある。

- [x] 待つ相手: P22
- [x] 作るもの: 障害の回数の上限と SLO の数の上限、知らない項目の検査の直し、Web の入力欄の割り算の端数の直し
- [x] 見える結果: 障害の回数の上限を 100 万回にした構成は、検査器に 37 秒かかっていた。「障害の回数の上限が大きすぎる」と、0.1 秒で断る
- [x] 単体: P9 と同じ規則。Rust は 622 件、Vitest は 294 件、ブラウザのテストは 70 件
- [x] 実物 1: 担当が再現した、答えが返らない 3 つの入力が、1 秒以内に断られれば合格。どれも 0.1 秒だった。合格した
- [x] 性能: 指標は、上限ちょうどの構成を、実物の Wasm で走らせる時間。node で測る。9 秒を超えたら失敗 (ADR-0038 のいちばん重い構成の時間)。検査器は 2.0 秒、所見は 2.7 秒だった
- [x] 実物 2: 画面の入力欄に 99.9 と書いて、0.999 が渡れば合格。合格した
- [x] 変異テスト: 見逃しが 0 なら合格。変えた 2 つのファイルの 97 個のうち、61 個でテストが落ち、36 個はコンパイルできなかった。見逃しは 0 だった

## P24 `fix(assess): remaining wrong answers of the review`

敵対レビューの指摘のうち、P21 から P23 で直さずに残した、誤った「満たす」を直す。重ねた `Sweep`、固定の処理時間、再送のある構成である。判断は ADR-0060 と ADR-0061 にある。

- [x] 待つ相手: P23
- [x] 作るもの: 重ねた `Sweep` の試す範囲、固定の処理時間の待ちの裾の下限、再送のある構成の失敗の割合の下限、画面の文
- [x] 見える結果: 3 台が 1 件をちょうど 1 秒で処理し、毎秒 2.955 件が届く構成は、目標 99.9% で「満たす」だった。「長く続くと、少なくとも 0.43% が timeout で失敗する」と出て、満たさない
- [x] 単体: P9 と同じ規則。Rust は 641 件、Vitest は 296 件、ブラウザのテストは 70 件
- [x] 実物 1: 固定の処理時間の下限が、別に解いた正確な値を超えなければ合格。10 通りの構成で、超えなかった。合格した
- [x] 実物 2: 下限が、シミュレーターの観測を超えなければ合格。5 つの seed で、超えなかった。合格した
- [x] 実物 3: 担当が再現した、`Sweep` を 2 つ重ねた構成の最悪が、担当の示した 07:54:27 になれば合格。なった。合格した
- [x] 実物 4: 既定の構成と、設計の表の構成の所見が、変える前と同じなら合格。`fixtures/` の出力は、1 つも書き直していない。合格した
- [x] 変異テスト: 見逃しが 0 なら合格。変えた 2 つのファイルの 210 個のうち、8 個を見逃し、11 個が、終わらない繰り返しになって時間切れで止まった。時間切れのうち 2 個は、P21 で入れた式のものである。繰り返しを、回数の決まった形に書き直し、テストを足した。やり直すと、182 個で、見逃しも時間切れも 0 だった

---
