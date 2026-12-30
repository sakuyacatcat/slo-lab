# ADR の一覧

技術的な判断を 1 件 1 ファイルで記録する。書き方は [ADR-0001](0001-record-decisions-as-adrs.md) にある。

| 番号 | 判断 | 状態 |
| --- | --- | --- |
| [0001](0001-record-decisions-as-adrs.md) | 技術判断を ADR として記録する | 採用 |
| [0002](0002-rust-engine-react-ui-wasm-boundary.md) | エンジンは Rust、UI は React と TypeScript、境界は Wasm と JSON にする | 採用 |
| [0003](0003-functional-core-and-dependency-direction.md) | 関数型コアと命令型シェルに分け、依存の向きをディレクトリで固定する | 採用 |
| [0004](0004-domain-types-newtype-brand-result.md) | ドメインの知識を newtype、branded type、Result で表す | 採用 |
| [0005](0005-determinism.md) | 同じ入力から同じ出力を得ることを、コードと CI の両方で守る | 採用 |
| [0006](0006-rust-lint-and-format.md) | Rust は rustfmt、clippy、cargo-deny で検査する | 採用 |
| [0007](0007-typescript-lint-and-format.md) | TypeScript は ESLint、Prettier、dependency-cruiser で検査し、TypeScript は 6 系に固定する | 採用 |
| [0008](0008-test-strategy.md) | テストは層ごとに役割を決め、性質ベーステストと変異テストで強さを確かめる | 採用 |
| [0009](0009-three-layer-test-names.md) | テストケースは「関数名、仕様、代表値と期待される挙動」の 3 層で書く | 採用 |
| [0010](0010-dependency-updates-mergeable-on-green-ci.md) | 依存の更新は、CI が通ればマージしてよい状態にする | 採用 |
| [0011](0011-wasm-build-and-type-generation.md) | Wasm は wasm-pack でビルドし、型は ts-rs で生成し、UI は Vite と pnpm で組む | 採用 |
| [0012](0012-design-system-cloudscape.md) | デザインシステムは Cloudscape を使う | 採用。画面のプロトタイプで確かめた |
| [0013](0013-rust-toolchain-via-rustup.md) | Rust の toolchain は rustup で入れ、版は rust-toolchain.toml が決める | 採用 |
| [0014](0014-rust-canary-as-excluded-workspace-member.md) | Rust の canary は workspace の member にし、既定の対象から外す | 採用 |
| [0015](0015-architecture-test-owns-rust-dependency-rules.md) | Rust の依存と lint の規則は、アーキテクチャテストが 1 か所で守る | 採用 |
| [0016](0016-checks-run-through-make.md) | 検査のコマンドは Makefile に 1 か所で書き、CI は make を呼ぶ | 採用 |
| [0017](0017-npm-for-web-packages.md) | web のパッケージ管理は npm にする | 採用 |
| [0018](0018-web-rules-and-canary.md) | web の規則は、本物の設定に canary を通して守る | 採用 |
| [0019](0019-wasm-boundary-build-and-checks.md) | Wasm の境界は wasm-pack で作り、型の生成、境界のテスト、画面のテストで守る | 採用 |
| [0020](0020-scheduled-checks-and-dependabot.md) | 決定的にできない検査は週 1 回の定期実行に置き、依存の更新は Dependabot に任せる | 採用 |
| [0021](0021-issue-harness.md) | issue の項目は 1 つの表で定義し、forms の生成、下書きの検査、聞き取りをそこから引く | 採用 |
| [0022](0022-boundary-integers-and-state-limit.md) | 境界の整数は u32 までにし、checker に状態数の上限を持たせる | 採用 |
| [0023](0023-value-ranges-and-spec-validation.md) | 値の型の受理範囲を決め、Spec の検証は slo-model に置く | 採用 |
| [0024](0024-kernel-state-identity.md) | kernel の状態は、attempt の番号を無視して比べる | 採用 |
| [0025](0025-checker-soundness-and-limit.md) | checker は上限のもとでも誤った答えを返さない。上限は 100,000 状態にする | 採用 |
| [0026](0026-simulator-generator-recovery-limit.md) | simulator は自前の乱数で動き、回復は観測の最後まで静かなときだけ言う | 採用 |
| [0027](0027-mutants-in-parallel-jobs.md) | 定期実行の変異テストは、変異を 4 つの job に分けて並べて走らせる | 採用 |
| [0028](0028-findings-from-one-seed-and-baseline-first.md) | 所見は 1 つの seed の観測を件数で持ち、障害なしの失敗を回復より先に読む | 採用 |
| [0029](0029-verdict-per-scene.md) | シミュレーションの根拠は、場面ごとの判定を持つ | 採用 |
| [0030](0030-latency-on-fault-free-scenes.md) | Latency は、障害のない場面だけで判定する | 採用 |
| [0031](0031-default-web-peak-300-five-apps.md) | 既定の Web は、ピーク 300 req/s、App 5 台にする | 採用 |
| [0032](0032-web-screen-state-and-layout.md) | 画面の状態は React の外に置き、値の規則は画面に書かない | 採用 |
| [0033](0033-pages-deploy-and-notices.md) | 画面は main に入るたびに GitHub Pages に配り、公開した URL で確かめる | 採用 |
| [0034](0034-sweep-reports-worst-fault-times.md) | シミュレーターは、完了がいちばん遅くなった障害の時刻を返す | 採用 |
| [0035](0035-show-simulated-counts-without-judging.md) | 重複と欠損の件数は、所見に載せるが、判定には使わない | 採用 |
| [0036](0036-batch-screen-takes-template-input.md) | batch の画面は、テンプレートの入力を受け取り、URL に入力を置く | 採用 |
| [0037](0037-prototypes-deleted-numbers-in-tests.md) | 使い捨てプロトタイプを消し、設計の数字はテストと fixture が持つ | 採用 |
| [0038](0038-work-limits-from-the-spec.md) | 仕事量の上限は構成から決め、届かなかった答えは「判定できない」にする | 採用 |
| [0039](0039-remove-echo.md) | 経路の確認用の `echo` をエンジンから消す | 採用 |
| [0040](0040-index-by-number-for-speed.md) | kernel は Item と attempt を番号で直接引き、予定表はヒープで持つ | 採用 |
| [0041](0041-compare-with-a-pinned-baseline.md) | 構成の比較は、基準を固定して、いまの構成と比べる | 採用 |
| [0042](0042-ack-order-on-the-screen.md) | ack の順番を、画面から切り替えられるようにする | 採用 |
| [0043](0043-service-time-distribution-on-the-screen.md) | 処理時間がばらつくかどうかを、画面から切り替えられるようにする | 採用 |
| [0044](0044-scenes-editor.md) | 場面と、検査する障害の回数の上限を、画面で編集できるようにする | 採用 |
| [0045](0045-check-up-to-processor-renaming.md) | 検査器は、処理役の番号の付け替えで移り合う状態を、1 つにまとめて調べる | 採用 |
| [0046](0046-estimate-availability-from-fault-frequencies.md) | 障害の頻度を入れたら、期間の失敗を見積もって、Availability の判定に入れる | 採用 |
| [0047](0047-reject-unknown-fields.md) | 知らない項目は、黙って捨てずに、場所つきで断る | 採用 |
| [0048](0048-estimate-on-time-runs-for-batch.md) | batch は、目標の割合と障害の頻度を入れたら、期限に間に合う確率を見積もって判定する | 採用 |
| [0049](0049-mix-normal-and-peak-in-the-estimate.md) | ピークが占める時間の割合を入れたら、通常とピークを混ぜて、1 つの見積もりにする | 採用 |
| [0050](0050-design-numbers-from-the-engine.md) | 設計の表の数字を、エンジンの数字に書き換え、fixture に固定する | 採用 |
| [0051](0051-wasm-size-limit.md) | Wasm の大きさの上限は gzip 後 500 kB とし、検査で守る | 採用 |
| [0052](0052-steady-state-by-queueing-formula.md) | 観測では見えない過負荷を、待ち行列の式で「満たさない」と答える | 採用 |
| [0053](0053-unwitnessed-recovery-is-cut-short.md) | 障害のあと 240 秒を見届けていない実行は、回復したとも、回復しないとも答えない | 採用 |
| [0054](0054-sweep-includes-both-ends.md) | `Sweep` は、実行の始めと終わりを含む時刻を試し、遅れる時刻の割合は、区間で数える | 採用 |
| [0055](0055-completion-when-writes-land.md) | 完了は、書き込みが揃った時刻とし、書き込みが失われた実行は、完了としない | 採用 |
| [0056](0056-store-failure-during-takeover.md) | 引き継ぎの最中に来た Store の障害は、引き継ぎが終わった時点で起こす | 採用 |
| [0057](0057-two-faults-before-the-deadline.md) | 期限に間に合う確率の見積もりは、期限までに 2 回以上起きる障害を数える | 採用 |
| [0058](0058-batch-items-per-worker.md) | batch のテンプレートは、Worker 1 台の担当分を、同じ大きさの Item に分ける | 採用 |
| [0059](0059-limits-and-misread-inputs.md) | 障害の回数の上限と SLO の数に上限を置き、書いたとおりに読めない入力を断る | 採用 |
| [0060](0060-stacked-sweeps-cover-the-extended-run.md) | 重ねた `Sweep` は、前の障害で延びた実行の終わりまでを試す | 採用 |
| [0061](0061-lower-bounds-for-fixed-service-and-retries.md) | 式でちょうどは決まらない構成は、失敗の割合の下限で「満たさない」と答える | 採用 |
| [0062](0062-rust-for-types-and-determinism-not-speed.md) | エンジンを Rust で書く理由は、速度ではなく、型と、機械によらない計算結果である | 採用 |
