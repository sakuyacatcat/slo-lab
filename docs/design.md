# SLO Lab 設計

> 2026-12-26 時点。[構想メモ](concept.md) を出発点にした MVP のモデルの設計。エンジンと UI のコードはまだない。
>
> 第 2 版である。2026-12-25 の敵対レビューで見つかった 7 系統の誤りを反映した。対応は「敵対レビューで直したこと」にある。
>
> 数字と判定は、はじめ使い捨てプロトタイプの実行結果だった。プロトタイプは消した ([ADR-0037](adr/0037-prototypes-deleted-numbers-in-tests.md))。いまは、Rust のテストと `fixtures/` が同じ数字を持つ。どの表がどのテストにあたるかは「数字の出どころ」にある。道具と構造の判断は [ADR](adr/README.md) に、実装の順番は [plan.md](plan.md) にある。

## この設計が決めること

SLO Lab の中心の体験を 1 つに絞る。設計者が対策を 1 つ変えると、ツールは影響を受ける要求を示し、その根拠を反例か数字で見せる。構想メモの「なぜこの構成が必要なのかを説明できる」は、この往復で実現する。

対策は要求を 1 つ満たし、別の要求を悪くすることがある。retry は crash で失う仕事を救うが、DB failover のあとの混雑を長引かせる。ツールはこの両方を見せる。

そのために次の 4 点を決めた。

1. Web と batch は同じ 1 つのモデルで扱う。テンプレートごとの違いはパラメータに閉じ込める。
2. プロトコルの意味は kernel が 1 か所で持つ。simulator と checker は、同じ kernel を動かす 2 つの driver である。
3. 結果はすべて `Finding` にする。`Finding` は根拠と仮定を必ず持つ。仮定は、simulator で試せるものは試す。
4. Availability SLO は「この障害を期間内に何回まで許容できるか」で答える。答えは数値ではなく、4 つの場合を持つ型にする。

## 中心のモデル

Web も batch も、同じ仕事をしている。仕事の単位 (Item) を処理役に届け、Store に効果 (effect) を 1 回だけ残し、届けた側に完了 (ack) を返す。届けた側は、待ちきれなければあきらめる。

| モデルの役割 | Web テンプレート | Batch テンプレート |
| --- | --- | --- |
| Item | request | checkpoint 間隔ぶんの records |
| Dispatcher | client と LB | Queue |
| Pool | App の replicas | Workers |
| Store | DB | Storage |
| ack | response | Queue からの削除 |
| 再送のきっかけ | client の timeout | visibility timeout |
| あきらめ | 最後の timeout で client が失敗とみなす | 受信回数の上限で dead letter に送る |

batch の「checkpoint から再開する」は、Item を小さくすることである。checkpoint なしは、Item が Worker 1 台の担当分と同じ大きさの場合にあたる。Item の数は Worker の数より少なくしない。checkpoint の間隔が並列の度合いを下げることはない。

対策と要求の関係は、配送の意味論としてよく知られた 3 段階になる。

| 構成 | 壊れる要求 | 理由 |
| --- | --- | --- |
| retry なし | 受理した仕事の完了 | 処理役が 1 台止まると、その Item は二度と完了しない |
| retry あり、冪等なし | 二重書き込み禁止 | 再送された attempt が effect をもう 1 回残す。遅いだけの attempt への再送でも、effect と ack のあいだの crash のあとの再送でも起きる |
| retry あり、冪等あり | なし | at-least-once の配送と冪等な effect で、効果は 1 回になる |

## 型

エンジンが読む仕様は `Spec` 1 つである。障害をいつ起こすか、どの負荷で測るかも `Spec` に入る。同じ `Spec` と seed からは同じ結果が出る。

```rust
struct Spec {
	stage: Stage,
	workload: Workload,
	slos: Vec<Slo>,
	faults: FaultBounds,      // checker が調べる障害の回数の上限
	scenarios: Vec<Scenario>, // simulator が走らせる場面。どれも FaultBounds の範囲内
}

struct Stage { delivery: Delivery, pool: Pool, store: Store }

struct Delivery { max_attempts: Attempts, redelivery: Redelivery, ack: AckOrder }
enum Redelivery {
	ClientRetry { timeout: Seconds }, // 送信から数える
	Visibility { timeout: Seconds },  // 処理開始から数える。待ち行列の中では timeout しない
}
enum AckOrder {
	// effect_at は、処理時間のうち出力が Store に届くまでの割合。
	// 0 は処理しながら書き出す。1 は最後にまとめて commit する。
	AfterEffect { effect_at: Ratio },
	// 受け取った時点で ack する。effect は処理が終わったときに数える。
	BeforeEffect,
}

struct Pool { replicas: Count, concurrency: Count, service: ServiceTime }
enum ServiceTime { Exponential { mean: Seconds }, Fixed(Seconds) }

struct Store { nodes: StoreNodes, idempotent_effect: bool }
enum StoreNodes {
	Single,
	Standby { replication: Replication, failover: Seconds },
}
enum Replication { Sync, Async { lag: Seconds } }

enum Workload {
	Open { normal: Rate, peak: Rate },        // Web。到着が続く
	Backlog { items: Count, start: Seconds }, // Batch。開始時刻に全量がある
}

enum Slo {
	Availability { objective: Ratio, window: Seconds },
	Latency { threshold: Seconds, objective: Ratio }, // 母集団は到着した全 Item。失敗は閾値超えに数える
	Completion { deadline: Seconds },                  // 全 Item が成功して終わる時刻
}

struct FaultBounds { processor_crashes: Count, store_failures: Count }

struct Scenario { load: Load, faults: Vec<TimedFault> }
enum Load { Normal, Peak, Backlog }
struct TimedFault { fault: Fault, at: FaultTime }
enum Fault { ProcessorCrash, StoreFailure }
enum FaultTime {
	At(Seconds),
	Sweep { points: Count }, // 障害なしの実行の始めから終わりまでを等分した点 (両端を含む) で 1 回ずつ試し、最悪を採る
}
```

型で防ぐ誤りは次のとおり。

- `StoreNodes::Single` は failover 時間を持てない。
- `effect_at` は `AfterEffect` の中にしかない。読まれない設定を書けない。
- `Seconds`、`Rate`、`Ratio`、`Count` は別の型にする。
- 処理能力は入力にしない。`replicas * concurrency / mean` から計算する。
- 障害の時刻は `Scenario` にしか書けない。`Spec` の外から渡す手段がない。

テンプレートは、利用者の言葉から `Spec` への関数である。`web(WebInput)` と `batch(BatchInput)` の 2 つを持つ。どちらも、作った `Spec` を検証に通し、`Spec` か誤りを返す。画面から来た batch の入力は、読んだままの数を受け取る `batch_from_words` に渡す。項目ごとに確かめ、断った項目をすべて返す ([ADR-0036](adr/0036-batch-screen-takes-template-input.md))。値の型の受理範囲と検証の規則は [ADR-0023](adr/0023-value-ranges-and-spec-validation.md) にある。「LB」「Worker」「records」「checkpoint 間隔」という言葉はこの層にだけある。既定の `Scenario` もテンプレートが作る。Web は通常負荷とピーク負荷のそれぞれで、障害なし、処理役 1 台の停止、Store の障害を走らせる。batch は障害なしと、処理役の停止の `Sweep` を走らせる。

## エンジン

### kernel

kernel は状態遷移の関係を 1 つだけ定義する。

```rust
enum Action {
	Dispatch(ItemId),          // 初回の送信、または再送
	GiveUp(ItemId),            // 届けた側があきらめる。attempt を使い切ったあとだけ
	Start(AttemptId, ProcId),  // 処理役が attempt を引き受ける
	Effect(AttemptId),         // Store に効果を残す。Store が応答できるときだけ
	Ack(AttemptId),
	Crash(ProcId),             // 障害。その処理役が持つ attempt はすべて消える
	Replicate(ItemId),         // Async のときだけ
	StoreFail,                 // 障害。応答している node が失われる
	StoreRecover,              // 残った node が応答を始める
}

fn guard(stage: &Stage, s: &State, a: Action, timing: Timing) -> bool;
fn apply(stage: &Stage, s: &mut State, a: Action);

enum Timing { Spurious, Timely }
```

`State` は次を持つ。

- Item ごとの attempt 数と結末。結末は「成功」か「あきらめ」で、先に起きたほうで決まる。あきらめたあとに ack が届いても成功にはならない。
- 生きている attempt。
- Store の生きている node の数、応答できるかどうか、応答している node と複製の effect 数。
- 処理役の生死と、残りの障害回数。

Store の障害はこう扱う。`StoreFail` は応答中の node を失わせる。複製があれば複製の内容が引き継がれ、`StoreRecover` まで応答できない。複製がなければ内容はすべて失われ、二度と応答しない。失われた node は、検査の範囲内では戻らない。処理役と同じ扱いである。

検証する性質も kernel が持つ。simulator と checker は同じ述語を読む。状態の等しさ、Store の状態の持ち方、`apply` の約束は [ADR-0024](adr/0024-kernel-state-identity.md) にある。kernel は `concurrency` を読まない。

| 性質 | 定義 | timing | 調べ方 |
| --- | --- | --- | --- |
| `NoDuplicateEffect` | どの Item も、応答中の node の effect 数が 1 以下 | `Spurious` | 不変条件 |
| `NoLostAckedWork` | 結末が成功の Item はどれも、応答中の node か引き継ぎ中の node の内容に effect が残っているか、まだ effect していない生きた attempt を持つ | `Spurious` | 不変条件 |
| `AlwaysCompletable` | 障害を含めて到達できるどの状態からも、それ以上の障害なしで、全 Item が成功し effect が残っている状態へ行ける | `Timely` | 逆向きの到達性 |

`Timing` は timeout の扱いを決める。`Spurious` は、attempt がまだ生きていても再送やあきらめが起きうる世界である。`Timely` は、その Item の attempt がすべて消えたときだけ再送やあきらめが起きる世界である。`Spurious` の振る舞いは `Timely` の振る舞いを含む。

安全性は `Spurious` で調べる。含む側で成り立てば、含まれる側でも成り立つからである。

`AlwaysCompletable` は `Timely` で調べる。`Spurious` では timeout が attempt を使い切ってから 1 回の crash で全滅させられるので、どんな有限の `max_attempts` でも違反になり、構成の良し悪しを区別できない。その代わり、この性質の判定は「timeout は attempt が失われたときだけ起きる」という仮定つきになる。この仮定が実際の時間のもとで成り立つかは、simulator が試す。

`AlwaysCompletable` は CTL の `AG EF done` である。`AG` は障害の辺を通り、`EF` は通らない。障害が助けになって完了する経路を数えない。公平性を仮定した「いつか必ず完了する」は MVP に入れない。

### checker driver

checker は、初期状態から `guard` が通る `Action` をすべて試す幅優先探索である。障害の回数は `FaultBounds` で打ち切る。違反を見つけたら、初期状態からの最短の `Action` 列を反例として返す。調べる Item は 1 個である。

### simulator driver

simulator は離散イベント方式である。到着、待ち行列、処理時間、timer、障害の時刻を持つ。プロトコルの状態は自分では書き換えない。`Spurious` の `guard` を確認してから `apply` を呼ぶだけである。`guard` が通らない手は取らない。Store が応答しないあいだ、effect を待つ attempt は処理役の枠を持ったまま待つ。

成功した件数も、あきらめた件数も、kernel の `State` から読む。simulator は独自の集計を持たない。

このため、simulator が通る状態はすべて、checker が `Spurious` で調べる状態に含まれる。安全性について、simulator は checker と食い違わない。`AlwaysCompletable` は `Timely` で調べているので、この包含は成り立たない。その差を埋めるのが、次の節の「試した仮定」である。

simulator は、timeout が生きている attempt に対して起きた回数を数える。これが 0 でなければ、`Timely` の仮定はその場面で破れている。

1 回の実行の長さは固定しない。障害ありの実行と障害なしの実行を同じ seed で走らせ、失敗の差を比べる。最後の障害のあと最低 240 秒は観測し、差が 0 の状態が 30 秒以上続いていたら回復とする。240 秒を見届けても失敗が収まらなければ「回復しない」と報告する。240 秒を見届ける前に上限に届いたら、「打ち切った」と報告する。到着の件数の上限でも、秒数の上限でも同じである。回復したとも、しないとも言わない ([ADR-0038](adr/0038-work-limits-from-the-spec.md)、[ADR-0053](adr/0053-unwitnessed-recovery-is-cut-short.md))。最初の版は「30 秒続けて 0 なら回復」としていた。ゆっくり崩れる構成で誤った答えを出すので改めた。乱数、回復、実行の上限は [ADR-0026](adr/0026-simulator-generator-recovery-limit.md) にある。

## 結果の型

```rust
struct Finding {
	requirement: Requirement,
	verdict: Verdict,              // Met | NotMet | Undetermined
	evidence: NonEmpty<Evidence>,  // 根拠は 1 つ以上
	assumptions: Vec<Assumption>,
}

enum Requirement { NoDuplicateEffect, NoLostAckedWork, AlwaysCompletable, Capacity, Slo(Slo) }

enum Evidence {
	Computed { quantity: Quantity, value: f64 },       // 値は有限
	// scenario は Spec の scenarios の添字。seed は 1 つ。verdict が None の場面は、判定に使わない
	Simulated { scenario: u32, observed: Observed, verdict: Option<Verdict> },
	Checked(CheckOutcome),
}

enum Quantity {
	CapacityAfterCrashes,             // 処理役が FaultBounds の回数だけ止まったあとの処理能力
	ErrorBudgetSeconds,               // 期間 × (1 − 目標)
	ErrorBudgetItems { load: Load },  // 到着率 × 期間 × (1 − 目標)
	RecoveryMargin { load: Load },    // 処理能力 − max_attempts × 到着率
}

enum Observed {
	NotMeasured,                              // Item が 1 つも到着しなかった、など
	Steady { failed: u32, arrivals: u32 },    // 障害のない場面で、成功しなかった Item
	Incident(IncidentAllowance),
	Within { succeeded: u32, arrivals: u32 }, // 閾値以内に成功した Item
	// 完了は At(Seconds) | AfterMaxSeconds | Never。時刻の並びは、`Sweep` の障害ごとに、
	// 完了がいちばん遅くなった障害の時刻 (ADR-0034)。
	Completion { completion: Completion, worst_fault_times: Vec<Seconds> },
	Duplicates(u32),                          // 2 回目からの書き込みの数。1 つの Item が 5 回書かれたら 4。判定には使わない (ADR-0035)
	Lost(u32),                                // ack のあとで書き込みが失われた Item。判定には使わない
}

enum CheckOutcome {
	Holds { bounds: FaultBounds, states: u32 },
	Violated { bounds: FaultBounds, trace: Vec<Action> },
	LimitReached { bounds: FaultBounds, states: u32 }, // 状態数の上限まで調べた。違反は見つかっていない
}

struct Assumption { kind: AssumptionKind, tested: Tested }
enum AssumptionKind { TimelyTimeouts, RestoredBetweenIncidents }
enum Tested {
	NotTested,
	Held,
	Broken { times: u32, scenario: u32 },
}
```

最初の版は、`Simulated` が平均と幅を持つ `Estimate` と seed の数を持ち、場面を写しで持っていた。seed を 1 つにしたこと、割合を件数の組で持つこと、場面を添字で指すことは [ADR-0028](adr/0028-findings-from-one-seed-and-baseline-first.md) で決めた。

要求と根拠の対応は次のとおり。1 つの `Finding` が、根拠の示す範囲を超えた主張をしない。

checker は、訪れる状態の数に上限を持つ。上限は 100,000 状態で、処理役の台数によらない。checker は、処理役の番号の付け替えで移り合う状態を 1 つにまとめて調べるので、調べる状態の数は台数で増えない ([ADR-0045](adr/0045-check-up-to-processor-renaming.md))。探索の進め方は [ADR-0025](adr/0025-checker-soundness-and-limit.md) にある。違反を見つけないまま上限に届いたら `LimitReached` を返す。その `Finding` は `Undetermined` にする。境界の整数を `u32` までにすることと合わせて、[ADR-0022](adr/0022-boundary-integers-and-state-limit.md) で決めた。プロトタイプには上限がない。

| 要求 | 根拠 | Met の条件 |
| --- | --- | --- |
| 二重書き込み禁止 | `Checked(NoDuplicateEffect)` | 違反なし |
| データ消失なし | `Checked(NoLostAckedWork)` | 違反なし |
| 受理した仕事を障害で失わない構造 | `Checked(AlwaysCompletable)` と、試した仮定 | 違反なし。仮定が破れた場面は `Broken` として並べる |
| 処理能力 | `Computed` | 障害後の処理能力が、ピーク負荷より大きい。同じでは足りない ([ADR-0052](adr/0052-steady-state-by-queueing-formula.md))。到着が続く workload にだけある |
| Availability | `Simulated`。場面ごとの `IncidentAllowance` | 下の節 |
| Latency | `Simulated`。全 Item のうち閾値以内に成功した割合 | 障害のないどの場面でも目標以上。障害のある場面の割合は、見せるだけで判定に使わない ([ADR-0030](adr/0030-latency-on-fault-free-scenes.md)) |
| Completion | `Simulated`。`Sweep` の最悪の完了時刻と、そのときの障害の時刻 | 全 Item が成功し、最悪でも期限以内 |

場面ごとの判定は、根拠の `verdict` に入る ([ADR-0029](adr/0029-verdict-per-scene.md))。判定に使う場面のうち、いちばん悪いものを `Finding` の判定にする。測れなかった場面が 1 つでもあり、満たさない場面がなければ、`Undetermined` である。

Web では、あきらめた request は Availability が数える。batch では、あきらめた Item が 1 つでもあれば Completion は NotMet になる。`AlwaysCompletable` が成り立つ構成でも、時間の設定が悪ければ Item は失われる。そのとき Completion は simulator の根拠で NotMet になり、構造の `Finding` は仮定が `Broken` と表示される。

## Availability SLO の答え方

構想メモは「推定可用性 99.97%」を出す想定だった。これには障害の頻度が要る。利用者はその値を知らないので、当て推量を入力することになる。MVP は向きを逆にし、障害 1 回の損失でエラーバジェットを割る。

頻度を知っている利用者は、あとから足した入力欄に、年あたりの回数を書ける。そのときは、期間に失敗する見込みの件数を見積もり、エラーバジェットと比べて、判定に入れる。「何回まで」の答えは、そのまま残る ([ADR-0046](adr/0046-estimate-availability-from-fault-frequencies.md))。ピークが占める時間の割合も書くと、通常とピークを混ぜた 1 つの見積もりにする ([ADR-0049](adr/0049-mix-normal-and-peak-in-the-estimate.md))。batch では、間に合う実行の割合の目標と頻度を書くと、1 回の実行が期限に間に合う確率を見積もって、Completion を判定する ([ADR-0048](adr/0048-estimate-on-time-runs-for-batch.md))。

答えは次の型である。割り算の結果をそのまま返さない。

```rust
enum IncidentAllowance {
	BaselineOverBudget { failed: u32, arrivals: u32 }, // 障害なしで予算を超える
	DoesNotRecover { observed_seconds: u32 },          // 障害のあと、混雑が解けない
	CutShort { observed_seconds: u32 },                // 回復を見届ける前に、到着の件数の上限に届いた
	FaultNotReached { observed_seconds: u32 },         // 障害の時刻より前に、実行の上限に届いた
	Unlimited,                                         // この障害は Item を失わない
	AtMost { times: u32, lost: u32, recovered_after: Seconds }, // 期間内にこの回数まで
}
```

障害のある場面は、先に障害なしの実行の失敗を読む。予算を超えていれば `BaselineOverBudget` と答え、回復したかどうかは読まない。順番の理由は [ADR-0028](adr/0028-findings-from-one-seed-and-baseline-first.md) にある。

200 req/s、30 日、99.95% のバジェットは 259,200 requests である。構想メモの Web の構成 (App 3 台、retry 2 回、DB は同期複製) での結果は次のとおり。数字は、エンジンを seed 1 で走らせたもので、`fixtures/assess/` の `memo-web` で始まる 4 つに固定してある ([ADR-0050](adr/0050-design-numbers-from-the-engine.md))。今の既定の構成は App 5 台で、数字が違う ([ADR-0031](adr/0031-default-web-peak-300-five-apps.md))。

| 場面 | 答え | 根拠 |
| --- | --- | --- |
| DB failover 30 秒 | `AtMost(5)` | 損失は 48,083 requests。回復まで 242 秒。seed 1 から 5 では、損失は 42,653 から 50,845 で、平均 47,317。回復は 217 から 256 秒 |
| App 1 台停止 | `Unlimited` | 損失 0。retry が処理中の request を救う |
| DB failover 30 秒、retry 3 回 | `DoesNotRecover` | 600 秒観測しても失敗が続く |
| ピーク 500 req/s | `BaselineOverBudget` | 処理能力 450 req/s を超えている。障害なしの 240 秒の観測で、119,739 件のうち 115,759 件 (96.7%) が失敗 |
| DB failover 30 秒、retry なし | `AtMost(25)` | 損失は 10,145 requests。回復まで 53 秒 |

retry は損失を 4 倍以上にする。failover のあいだ、timeout した request が再送され、待ち行列が 2 倍の速さで伸びるからである。列は「処理能力 − 再送を含む負荷」の速さでしか減らない。retry 2 回なら 450 − 400 = 50 件/秒で、12,000 件の列が消えるまで 240 秒かかる。観測した回復時間 (242 秒) と合う。retry 3 回なら 600 件/秒が 450 件/秒を上回り、列は減らない。この「回復の条件」は `Computed` の根拠として `Finding` に添える。

`AtMost` は、障害と障害のあいだに構成が元に戻るという仮定のもとでの値である。この仮定は `assumptions` に載せる。

**240 秒の観測では見えない過負荷は、待ち行列の式で答える** ([ADR-0052](adr/0052-steady-state-by-queueing-formula.md))。シミュレーターは、空の状態から 240 秒ほどを観測する。負荷が処理能力に近いと、その長さでは失敗が見えない。場面ごとに、その場面の停止のあとに残る処理役と、その場面の負荷で、長く続いたときの様子を M/M/c の式で計算する。負荷が処理能力以上なら、待ち行列は伸び続ける。再送のない構成なら、timeout までに終わらない割合が、そのまま失敗の割合である。再送が処理能力を超える構成なら、待ち時間がいちど timeout を超えると回復しない。式が「満たさない」と言えるときは、観測によらず、その場面を「満たさない」と答える。式が「満たす」と言うことはない。処理時間が固定の構成と、再送のある構成は、失敗の割合が式でちょうどは決まらない。下限を計算し、下限が予算を超えれば、満たさないと答える ([ADR-0061](adr/0061-lower-bounds-for-fixed-service-and-retries.md))。

時間ベースのエラーバジェット (30 日、99.95% で 21.60 分) は `Computed` として別に出す。

## Wasm と UI の境界

- エンジンの公開関数は `simulate`、`check`、`assess` の 3 つである。どれも `Spec` と seed だけから結果が決まる。
- 境界は JSON で渡す。Wasm 側は入口で `Spec` に parse し、内側では再検証しない。parse は、`Scenario` の障害が `FaultBounds` を超えないことも確かめる。
- UI は Web Worker でエンジンを呼ぶ。UI の状態は `Spec` 1 つで、画面は `Spec` と `Finding` の列から描く。
- GitHub Pages にはサーバーがない。`Spec` を URL に入れて設計を共有する。
- 画面の配置は、HTML の使い捨てプロトタイプを並べて決めた。決めた配置は [ADR-0032](adr/0032-web-screen-state-and-layout.md) にある。

## MVP の範囲

構想メモ 9 章の各行は、次の要素に対応する。

| 構想メモの行 | この設計での要素 |
| --- | --- |
| Web アプリ (LB + App + DB) | `web(WebInput) -> Spec` |
| バッチ (Queue + Worker + Storage) | `batch(BatchInput) -> Spec` |
| 固定負荷、ピーク負荷 | `Workload::Open { normal, peak }` と `Workload::Backlog` |
| Crash、Timeout、Retry | `Action::Crash`、`Redelivery`、`max_attempts`、`Action::GiveUp` |
| Availability、Latency、Completion | `Slo` の 3 つの variant |
| 離散イベントシミュレーション | simulator driver |
| BFS の有限状態モデル検査 | checker driver |
| 冪等性、データ消失、障害耐性 | `NoDuplicateEffect`、`NoLostAckedWork`、`AlwaysCompletable` |
| Rust、Wasm、GitHub Pages | エンジンは Rust の workspace で、crate の構成は ADR-0003 にある |
| React、TypeScript | UI。型は Rust から生成する |

MVP に入れないものと理由は次のとおり。

- コスト推定、3 つ以上の構成の比較表、自動最適化。まず 1 つの構成を正しく評価する。2 つの構成の比較は、基準を固定する形で入れた ([ADR-0041](adr/0041-compare-with-a-pinned-baseline.md))。
- 障害頻度からの推定可用性と、「99% の実行が期限に間に合う」という確率の SLO は、頻度を入力した構成にだけ出す形で、あとから入れた ([ADR-0046](adr/0046-estimate-availability-from-fault-frequencies.md)、[ADR-0048](adr/0048-estimate-on-time-runs-for-batch.md))。
- 時間付きモデル検査、確率的モデル検査、公平性つきの Liveness。
- 止まった node の復帰、load shedding、timeout した処理の取り消し。
- 複数 stage の構成、AZ、network partition、autoscaling。`Stage` は 1 つに固定する。
- YAML。`Spec` の JSON を先に固める。
- Lean による証明。kernel の不変条件を Lean で述べるのは、kernel が固まってからにする。

## プロトタイプが示したこと

プロトタイプは、エンジンを作る前に、モデルの形を確かめるために書いた Python のスクリプトである。エンジンができたので消した。この章が示すことは、いまはエンジンが示す。**この章の数字は、エンジンの数字に書き換えてある** ([ADR-0050](adr/0050-design-numbers-from-the-engine.md))。どの数字も、`fixtures/` の名前で引ける。対応は、章の終わりの「数字の出どころ」にある。

**Web と batch は 1 つの kernel で扱える。** kernel は timeout の数え方、処理時間の分布、workload の種類を読まない。

**checker は対策ごとに期待どおりの判定と最短の反例を返す。** Item 1 個、処理役 2 台、crash 1 回まで。Item 2 個でも 9 件すべて同じ判定だった。

| 構成 | 違反 | 最短の反例 |
| --- | --- | --- |
| retry なし | `AlwaysCompletable` | dispatch、start、crash |
| retry あり、冪等なし | `NoDuplicateEffect` | dispatch、dispatch、start、effect、start、effect |
| retry あり、冪等あり | なし | |
| replica 1 台 | `AlwaysCompletable` | crash |
| Store 1 台、Store 障害 1 回 | `NoLostAckedWork` | dispatch、start、effect、ack、store_fail |
| 同上 | `AlwaysCompletable` | store_fail |
| Store 非同期複製、Store 障害 1 回 | `NoLostAckedWork` | dispatch、start、effect、ack、store_fail |
| 同上 | `AlwaysCompletable` | dispatch、start、effect、store_fail |
| Store 同期複製、Store 障害 1 回 | なし | |
| Store 同期複製、Store 障害 2 回 | `NoLostAckedWork` | dispatch、start、effect、ack、store_fail、store_recover、store_fail |
| 同上 | `AlwaysCompletable` | store_fail、store_recover、store_fail |
| effect の前に ack | `NoLostAckedWork`、`AlwaysCompletable` | dispatch、start、ack、crash |

**simulator は構想メモの数字を再現する。**

| 構想メモの値 | エンジン | 根拠の種類 |
| --- | --- | --- |
| App 1 台停止時の処理能力 300 req/s | 300 req/s | `Computed` |
| 障害中の成功率 100.00% (200 req/s) | 100.00%。損失は 0 件。300 ms 以内は、59,894 件のうち 59,893 件 | `Simulated`、1 seed |
| 推定処理時間 3 時間 35 分 | 03:35 に完了。checkpoint なしでも同じ | `Simulated`、処理時間は固定 |
| 許容停止 21.60 分 | 21.60 分 | `Computed` |

構想メモは、許容停止の隣に「消費 46.3%、残り 11.60 分」と書いていた。10 分止まったときの消費である。エンジンは、止まった時間を入力に取らないので、この値は出さない。代わりに、障害の頻度を入れると、エラーバジェットの何 % を使う見込みかを出す ([ADR-0046](adr/0046-estimate-availability-from-fault-frequencies.md))。

**batch の判定は、障害の時刻を 8 通り試した最悪で決まる。**

| 構成 | 最悪の完了 | 06:00 の期限 | 重複 | 欠損 |
| --- | --- | --- | --- | --- |
| 1,000 records ごとに checkpoint | 5 時間 08 分 | Met | 0 | 0 |
| checkpoint なし | 6 時間 58 分 | NotMet | 0 | 0 |
| 冪等なし | 5 時間 08 分 | Met | 1 Item | 0 |
| effect の前に ack、checkpoint なし | 完了しない | NotMet | 0 | 1 Item |

8 通りの時刻は、障害のない実行の始めから終わりまでを等分した点で、両端を含む ([ADR-0054](adr/0054-sweep-includes-both-ends.md))。checkpoint があると、始めに止まるのがいちばん遅い。完了は、書き込みが揃った時刻である。ack を返した Item の書き込みが失われた実行は、完了しない ([ADR-0055](adr/0055-completion-when-writes-land.md))。

**simulator と checker は、安全性について同じ向きを指す。** 冪等なしの構成で、simulator は crash による重複を数えた。effect の前に ack する構成で、simulator は crash による欠損を数えた。どちらも checker が違反と判定する構成である。

### 数字の出どころ

この章と「Availability SLO の答え方」の表の数字を持っている fixture と、それを確かめるテストである。fixture は、エンジンの応答をそのまま固定したもので、`make rust-test` と `make web-test` が、ネイティブと実物の Wasm の両方で突き合わせる。

| 表 | fixture | テスト | 一致の形 |
| --- | --- | --- | --- |
| checker の判定表 (9 構成、12 行) | `fixtures/check/` の 9 つ。`no-retry`、`retry-without-idempotency`、`retry-with-idempotency`、`single-replica`、`single-store-one-failure`、`async-standby-one-failure`、`sync-standby-one-failure`、`sync-standby-two-failures`、`ack-before-effect` | `crates/check/tests/check/check.rs` の「判定表の 9 構成」。Item 2 個の一致は、同じファイルの「item 2 個で retry なしの 216 構成」 | 判定と、反例の手の並びが、表と同じ |
| 構想メモの値: 処理能力 300 req/s | `fixtures/assess/memo-web` の処理能力の所見 | `crates/assess/tests/assess/findings.rs` の「既定の web で処理時間が指数分布なら毎秒 300 件」 | 同じ値 |
| 構想メモの値: 障害中の成功率 100.00% | `fixtures/assess/memo-web` の 2 つ目の場面 | `crates/sim/tests/sim/simulate_open.rs` の「200 件毎秒で app 1 台が停止」 | 同じ値。損失 0 件 |
| 構想メモの値: 推定処理時間 3 時間 35 分 | `fixtures/sim/default-batch` | `crates/sim/tests/sim/simulate_backlog.rs` の「障害なしなら 3 時間 35 分」 | 100 万分の 1 秒まで同じ |
| 構想メモの値: 許容停止 21.60 分。バジェット 259,200 requests | `fixtures/assess/default-web` | `crates/assess/tests/assess/findings.rs` の「30 日の 99.95% なら 21.6 分と 259,200 件」 | 同じ値 |
| Availability の表 (5 場面) | `fixtures/assess/memo-web` (DB failover、App 1 台停止)、`memo-web-retry-3`、`memo-web-peak-500`、`memo-web-no-retry`。seed 1 から 5 の損失と回復は `fixtures/sim/memo-web-failover-seed-1` から `-seed-5` | `crates/wasm/tests/assess.rs` の「設計の表の構成の入力と応答が fixtures と一致する」。`crates/assess/tests/assess/assess.rs` の「設計の availability の表の 5 場面を 4 通りの答えに分ける」 | 答えも、損失も、回復の秒数も、表と同じ |
| batch の表 (4 構成) | `fixtures/sim/default-batch`、`batch-without-checkpoint`、`batch-not-idempotent`、`batch-ack-first`。1 行目の所見は `fixtures/assess/default-batch` | `crates/sim/tests/sim/simulate_backlog.rs` の「構想メモと設計の batch の表を再現する」 | 完了の時刻は 100 万分の 1 秒まで同じ。重複と欠損の件数は同じ |
| 敵対レビューの系統 1: Store の障害 | `fixtures/check/single-store-one-failure`、`fixtures/check/sync-standby-two-failures`、`fixtures/sim/single-store-failure` | `crates/sim/tests/sim/simulate_open.rs` の「1 台の store が失われる 120 秒」 | 判定は同じ。成功率 10.15% は、fixture の件数と同じ |
| 敵対レビューの系統 2: あきらめ | `fixtures/sim/memo-web-failover-seed-1` (失敗とあきらめの件数)、`fixtures/assess/short-visibility-timeout` | `crates/sim/tests/sim/simulate_backlog.rs` の「処理時間より短い visibility timeout」。`crates/assess/tests/assess/assess.rs` の同じ名前のテスト | 失敗 48,083 件とあきらめ 48,083 件が同じ。仮定が 4 回破れ、Completion が NotMet になることも同じ |
| 敵対レビューの系統 6: Latency の母集団 | `fixtures/sim/overloaded-short-timeout` | `crates/sim/tests/sim/simulate_open.rs` の「timeout 100 ミリ秒の過負荷」。`crates/assess/tests/assess/assess.rs` の「成功率が約 1 パーセントの過負荷」 | 成功した 125 件と、300 ms 以内に成功した 125 件が同じ。成功率 0.10% も同じ |
| 敵対レビューの系統 7: 反例が 4 手 | `fixtures/check/async-standby-one-failure` | 判定表のテスト | 同じ |

テストのなかには、件数を範囲で確かめるものが残っている。プロトタイプの数字と比べていたころの名残である。プロトタイプは Python の乱数を使い、エンジンは自前の乱数を使う (ADR-0026)。同じ seed でも、同じ件数にはならなかった。いまの表は、エンジンの数字なので、fixture と 1 件も違わない。プロトタイプが出していた「平均 48,179」「49.87%」「10,583 件」「1.20%」は、表から消した。

## 敵対レビューで直したこと

| 系統 | 誤り | 直し方 | 直ったことの確認 |
| --- | --- | --- | --- |
| 1 | 複製のない Store が失われても「データ消失なし」。待機 1 台が何回の障害にも耐える。simulator が落ちる | Store を node の数で持つ。失われた node は戻らない。simulator は `guard` が通らない手を取らず、待つ | Store 1 台の障害で `NoLostAckedWork` が違反。同期複製は障害 2 回で違反。simulator は最後まで走り、600 秒の成功率は 10.15% (60 秒に失われ、そのあとは 1 件も成功しない) |
| 2 | checker が「完了できる」と言う構成で simulator が Item を失う。あきらめが kernel の外にある | `GiveUp` を kernel の `Action` にした。成功の件数は kernel から読む。`AlwaysCompletable` の仮定を simulator が試す | failover の場面で、simulator の失敗 48,083 件と kernel のあきらめ 48,083 件が一致。visibility timeout が処理時間より短い構成は、checker が Holds、仮定が 4 回 `Broken`、Completion は NotMet |
| 3 | 許容回数が観測時間で変わる。損失 0 で割り算ができない。障害なしで予算が燃える場合を表せない | 回復するまで測る。答えを `IncidentAllowance` にした | 上の Availability の表。5 つの場面が 4 つの variant に分かれた |
| 4 | 同じ `Spec` と seed で合否が逆になる | 障害の時刻と負荷を `Scenario` として `Spec` に入れた。時刻が分からない障害は `Sweep` で最悪を採る | 同じ入力と seed の 2 回の実行で出力が一致。batch の判定は 8 つの時刻の最悪で決まる |
| 5 | checkpoint なしが並列も失う。batch の simulator が crash による重複を見せない | Item の数を Worker の数以上に保つ。effect と ack のあいだに時間を置く | checkpoint なしでも障害なしなら 3 時間 35 分。冪等なしで重複 1 Item |
| 6 | Latency を成功した request だけで測る | 母集団を到着した全 Item にした | 成功率 0.10% の場面で、300 ms 以内も全体の 0.10% (119,739 件のうち 125 件)。NotMet |
| 7 | 性質の定義が実装と違う。timing の説明が誤り。反例が最短でない | 定義を述語どおりに書いた。`EF` は障害の辺を通らない | 非同期複製の `AlwaysCompletable` の反例が 5 手から 4 手になった |

敵対者の再現スクリプトのうち、新しいプロトタイプでそのまま動いたものは、すべて直った側の出力を返した。内部の構造を直接読むスクリプトは、構造が変わったので動かなかった。その系統は上の表の確認で代えた。

## 2 回目の敵対レビュー

今のエンジンに、3 つの担当で敵対レビューをかけた。検査器と kernel、Web の所見と見積もり、batch と入力の境界である。担当は、コードを読み、実物の Wasm を走らせて、誤った答えを探した。指摘は、どれも実物のエンジンで再現してから、直すかどうかを決めた。

**検査器は、破れなかった。** 担当は、kernel を読んで、対称性を使わない探索を別に書き、約 6,700 の構成で、判定と、最短の反例の長さと、状態の数を突き合わせた。食い違いは 0 だった。Item 2 個でも、864 の構成で判定が同じだった。シミュレーターが重複や欠損を数えた 892 の構成で、検査器が「成り立つ」と言ったものは、なかった。

**Web の所見**

| 指摘 | 直し方 | 状態 |
| --- | --- | --- |
| 負荷が処理能力に近い構成が、240 秒の観測では失敗せず、どの所見も「満たす」になる。利用率 98.5% で、定常では 6.8% が失敗する構成が、10 個の seed のどれでも「満たす」 | 待ち行列の式で、長く続いたときの様子を計算する。式が「満たさない」と言えれば、観測によらず満たさない | 直した ([ADR-0052](adr/0052-steady-state-by-queueing-formula.md)) |
| 負荷が処理能力以上でも、client が長く待つ構成は、240 秒では誰も timeout しない。「191,689 件のうち 0 件が失敗」で「満たす」 | 負荷が処理能力以上なら、満たさない。処理能力の所見も、ピークと同じでは満たさない | 直した (ADR-0052) |
| 停止のあとに残る処理役が負荷ぎりぎりの構成が、最初の静かな 30 秒で「回復した」になる。損失は seed で 3 件から 41,989 件まで動く | 停止のあとに残る構成を、同じ式で計算する。再送のない構成と、再送が処理能力を超える構成で答える | 直した (ADR-0052)。再送のある構成は、どの送信も timeout する割合の下限で答える ([ADR-0061](adr/0061-lower-bounds-for-fixed-service-and-retries.md))。失敗がときどき出るだけの構成は、残る |
| 360 秒より遅い障害が、30 秒静かなだけで「何回でも」になる | 240 秒を見届けていなければ、「打ち切った」と答える | 直した ([ADR-0053](adr/0053-unwitnessed-recovery-is-cut-short.md)) |
| 害のない停止を 575 秒に置くと、「回復しない」になる | 同じ。見ていない時間について、回復しないと言わない | 直した (ADR-0053) |
| 毎秒 0.02 件のように到着が少ないと、240 秒に 4 件しか届かず、「4 件のうち 0 件が失敗」で「満たす」になる | | 直していない。件数は画面に出る (ADR-0026) |
| 境界の近くでは、seed で判定が変わる。ピーク 355 件/秒では、10 個の seed のうち 3 個が「満たす」 | | 直していない。所見は 1 つの seed から作る (ADR-0028) |
| 固定の処理時間で、負荷が処理能力に近い構成が、240 秒の観測では失敗せず「満たす」になる | 失敗の割合の下限を計算し、予算を超えれば満たさない | 直した ([ADR-0061](adr/0061-lower-bounds-for-fixed-service-and-retries.md))。下限が予算を下回る構成は、残る |

見積もりの計算 (ADR-0046、ADR-0049) は、450 の構成で、担当が別に計算した値と合った。

**シミュレーター、batch、入力の境界**

指摘は、どれも再現した。直したものと、まだ直していないものがある。

| 指摘 | 状態 |
| --- | --- |
| `Sweep` が、いちばん悪い時刻を試さない。checkpoint のある batch は、始めの停止がいちばん遅くなるのに、最初に試すのは実行の 1/16 の時刻である。既定の batch は、期限を 05:05 にすると「満たす」だが、00:30:01 の停止では 05:07:47 に終わる | 直した ([ADR-0054](adr/0054-sweep-includes-both-ends.md))。障害を重ねた場面は、前の障害で延びた終わりまでを試す ([ADR-0060](adr/0060-stacked-sweeps-cover-the-extended-run.md)) |
| 「書き込みの前に ack」の batch は、完了の時刻が、最後の ack の時刻になる。3 時間かかる実行が、始めた時刻に完了したと出る | 直した ([ADR-0055](adr/0055-completion-when-writes-land.md)) |
| 期限に間に合う確率の見積もり (ADR-0048) は、下限になっていない。障害が 1 回起きた実行は長くなるので、2 回目が起きる時間が、式の想定より長い | 直した ([ADR-0057](adr/0057-two-faults-before-the-deadline.md)) |
| 遅れる時刻の割合が、8 つの時刻の標本では、実際より小さく出ることがある | 直した (ADR-0054)。遅れる時刻が、点と点のあいだにだけある構成は、残る |
| checkpoint の間隔が全量を割り切らないと、端数の 1 つぶんが、まるごと 1 つの Item になる。仕事の量が、最大で約 2 倍になる | 直した ([ADR-0058](adr/0058-batch-items-per-worker.md)) |
| DB の引き継ぎの最中に起きた 2 回目の Store の障害が、黙って捨てられる。60 秒と 70 秒の障害は「826 回まで」、60 秒と 100 秒は「回復しない」 | 直した ([ADR-0056](adr/0056-store-failure-during-takeover.md)) |
| 1 つの場面に障害を数千個書いた入力や、Latency の SLO を数千個書いた入力で、所見に 14 秒から 137 秒かかる。停止の回数の上限を 100 万回にすると、検査器に 37 秒かかる | 直した ([ADR-0059](adr/0059-limits-and-misread-inputs.md)) |
| 項目の名前の末尾に数字を付けた知らない項目 (`on_time2`) が、黙って捨てられる。オブジェクトの代わりに配列を書いても通る | 直した (ADR-0059) |
| Web の入力欄に 99.9 と書くと、0.9990000000000001 が送られる | 直した。入力欄の数を割るときに、割り算の端数を落とす |
| batch の Storage の障害は、1 回では実行を遅らせない。テンプレートが、引き継ぎを 0 秒の同期複製に固定している | 直していない。テンプレートに、引き継ぎの時間の入力がない |
| 検査器は、再配信の種類を読まない。処理開始から数える timeout の構成で、反例が「処理を始める前に 2 回届ける」になる。判定は変わらない | 直していない。判定と反例の長さは変わらない。同じ長さの、起こりうる反例がある |
| 重複の件数は、2 回以上書き込まれた Item の数ではなく、2 回目からの書き込みの数である | 説明を直した。数え方は変えていない |

## まだ証明していないこと

- 今のエンジンには、2026-12-28 に敵対レビューをかけた。結果は、上の「2 回目の敵対レビュー」にある。直していない点も、そこにある。
- Rust と Wasm での速度は、測った。既定の Web の所見は、ブラウザの Worker で 3 秒以内に出る (計画の P9)。重い構成は、構成から決まる上限で打ち切る ([ADR-0038](adr/0038-work-limits-from-the-spec.md))。検査器の時間は [ADR-0045](adr/0045-check-up-to-processor-renaming.md) にある。配る Wasm は gzip 後 222 kB で、上限は 500 kB である ([ADR-0051](adr/0051-wasm-size-limit.md))。
- Item 1 個の検査で十分だという主張は、証明していない。第 2 版の kernel では、432 の構成で Item 2 個と判定が一致した。
- checker の状態数は `max_attempts` と処理役の数で増える。敵対者の報告では、第 1 版で Item 2 個、処理役 3 台、`max_attempts` 5 が 200 万状態を超えた。第 2 版では測っていない。処理役の対称性を使う削減は、[ADR-0045](adr/0045-check-up-to-processor-renaming.md) で入れた。状態の数は、処理役の数では増えなくなった。
- p99 レイテンシは処理時間の分布の仮定に強く依存する。
- LB は「全 replica で共有する 1 本の待ち行列」として近似している。
- 「回復しない」という判定は、処理役が期限切れの仕事を捨てないという仮定に依存する。
- `effect_at` は 1 つの時刻で「出力が見え始める」と「出力が揃う」の両方を表す。書き出しの途中で止まった出力の量は数えない。
- Item の数が Worker の数の倍数でないと、最後の周回で空く Worker が出る。5 Items、Worker 3 台では 4 時間 12 分になる。

## 判断を仰ぎたい点

実行では決められない、プロダクトの判断が 3 つある。

1. Availability を「許容できる障害回数」で答える方針でよいか。構想メモの「推定可用性」からの変更である。→ この答え方は残す。障害の頻度を入れた構成では、期間の失敗の見積もりを足し、判定に入れる ([ADR-0046](adr/0046-estimate-availability-from-fault-frequencies.md))。
2. `AckOrder` を利用者が触れる項目にするか。batch の「欠損なし」を見せる唯一の項目である。→ 触れる項目にした。Web と batch の入力欄に、切り替えを置いた ([ADR-0042](adr/0042-ack-order-on-the-screen.md))。
3. Lean をいつ、どこに使うか。この設計は MVP の外に置いた。
