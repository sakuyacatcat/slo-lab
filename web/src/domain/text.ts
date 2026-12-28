import type { Action } from "../generated/Action";
import type { Assumption } from "../generated/Assumption";
import type { CheckOutcome } from "../generated/CheckOutcome";
import type { Completion } from "../generated/Completion";
import type { Basis } from "../generated/Basis";
import type { Estimate } from "../generated/Estimate";
import type { Evidence } from "../generated/Evidence";
import type { Fault } from "../generated/Fault";
import type { Finding } from "../generated/Finding";
import type { IncidentAllowance } from "../generated/IncidentAllowance";
import type { Load } from "../generated/Load";
import type { Observed } from "../generated/Observed";
import type { Requirement } from "../generated/Requirement";
import type { SceneVerdict } from "../generated/SceneVerdict";
import type { Spec } from "../generated/Spec";
import type { TimedFault } from "../generated/TimedFault";
import type { Unsteady } from "../generated/Unsteady";
import type { Verdict } from "../generated/Verdict";
import { clock, count, decimal, percent, share } from "./number";

/** 判定の見せ方。`status` は、色と印を決める。 */
export type Status = {
  readonly status: "success" | "error" | "warning" | "stopped" | "info";
  readonly label: string;
};

export function verdictStatus(verdict: Verdict | SceneVerdict): Status {
  switch (verdict) {
    case "met":
      return { status: "success", label: "満たす" };
    case "notMet":
      return { status: "error", label: "満たさない" };
    case "undetermined":
      return { status: "warning", label: "判定できない" };
    case "notJudged":
      return { status: "stopped", label: "判定に使わない" };
  }
}

/** 構成の部品の呼び名。Web と batch で違う。`Spec` は、どちらの呼び名も持たない。 */
export type Words = {
  /** 仕事を送る側。 */
  readonly sender: string;
  /** 仕事の 1 つ。 */
  readonly item: string;
  /** 1 つの仕事を届ける 1 回。 */
  readonly attempt: string;
  readonly processor: string;
  readonly store: string;
  /** 処理が終わったことを、送る側に伝える動作。 */
  readonly ack: string;
};

const WEB: Words = {
  sender: "client",
  item: "request",
  attempt: "送信",
  processor: "App",
  store: "DB",
  ack: "response を返す",
};

const BATCH: Words = {
  sender: "Queue",
  item: "Item",
  attempt: "配信",
  processor: "Worker",
  store: "Storage",
  ack: "ack を返す",
};

/** 到着が続く構成は Web の呼び名、始めに全量がある構成は batch の呼び名で書く。 */
export function wordsOf(spec: Spec): Words {
  switch (spec.workload.kind) {
    case "open":
      return WEB;
    case "backlog":
      return BATCH;
  }
}

export function requirementLabel(requirement: Requirement): string {
  switch (requirement.kind) {
    case "noDuplicateEffect":
      return "二重書き込み禁止";
    case "noLostAckedWork":
      return "データ消失なし";
    case "alwaysCompletable":
      return "受理した仕事を障害で失わない構造";
    case "capacity":
      return "処理能力";
    case "slo":
      break;
  }
  const { slo } = requirement;
  switch (slo.kind) {
    case "availability":
      return `Availability ${percent(slo.objective)} (${decimal(slo.window / 86_400, 2)} 日)`;
    case "latency":
      return `Latency ${decimal(slo.threshold * 1000, 3)} ms 以内が ${percent(slo.objective)}`;
    case "completion":
      return `Completion ${clock(slo.deadline)} までに完了`;
  }
}

function evidenceKind(evidence: Evidence): string {
  switch (evidence.kind) {
    case "checked":
      return "検査";
    case "computed":
      return "計算";
    case "simulated":
      return "シミュレーション";
    case "estimated":
      return "見積もり";
  }
}

/** 根拠の種類を、出てきた順に重複なく並べる。 */
export function evidenceKinds(finding: Finding): readonly string[] {
  return [...new Set(finding.evidence.map(evidenceKind))];
}

function loadLabel(load: Load): string {
  switch (load) {
    case "normal":
      return "通常";
    case "peak":
      return "ピーク";
    case "backlog":
      return "全量";
  }
}

function faultLabel(fault: Fault, words: Words): string {
  switch (fault) {
    case "processorCrash":
      return `${words.processor} 1 台停止`;
    case "storeFailure":
      return `${words.store} の障害`;
  }
}

function timedFaultLabel({ fault, at }: TimedFault, words: Words): string {
  switch (at.kind) {
    case "at":
      return `${decimal(at.time, 3)} 秒に ${faultLabel(fault, words)}`;
    case "sweep":
      return `${faultLabel(fault, words)}を ${count(at.points)} 通りの時刻で`;
  }
}

function loadRate(spec: Spec, load: Load): string {
  const { workload } = spec;
  switch (workload.kind) {
    case "open":
      return load === "peak"
        ? `${decimal(workload.peak, 3)} 件/秒`
        : `${decimal(workload.normal, 3)} 件/秒`;
    case "backlog":
      return `${count(workload.items)} 件`;
  }
}

/**
 * 見積もりの前提。到着が続く構成では「ピーク 300 件/秒が続くとして」、batch では「全量 1,000 件の実行 1 回」。
 * 通常とピークを混ぜたときは、ピークが占める時間の割合を書く。
 */
export function estimateLabel(spec: Spec, basis: Basis): string {
  const label = (load: Load) => `${loadLabel(load)} ${loadRate(spec, load)}`;
  switch (basis.kind) {
    case "load":
      return basis.load === "backlog"
        ? `${label(basis.load)}の実行 1 回`
        : `${label(basis.load)}が続くとして`;
    case "mixed":
      return `時間の ${decimal(basis.peak_share * 100, 4)}% が${label("peak")}、残りが${label("normal")}として`;
  }
}

/** 障害の頻度からの見積もりを、文にする。 */
export function estimateText(estimate: Estimate): string {
  switch (estimate.kind) {
    case "expected": {
      const { failures, budget, availability } = estimate;
      const used =
        budget > 0
          ? `予算 ${count(budget)} 件の ${decimal((failures / budget) * 100, 1)}%`
          : "失敗してよい件数は 0 件";
      return `期間に ${count(failures)} 件を失う見込み (${used})。可用性の見込みは ${decimal(availability * 100, 4)}%`;
    }
    case "onTime": {
      const { on_time: onTime, objective, faults } = estimate;
      return `期限に間に合う確率は ${decimal(onTime * 100, 2)}% 以上 (目標 ${decimal(objective * 100, 4)}%)。期限までに障害が起きる見込みは ${decimal(faults, 4)} 回。その間に 2 回以上起きる実行は、間に合わないものとして数える`;
    }
    case "unbounded":
      return "障害のない場面か、頻度を入れた障害のあとで、失敗が収まらない。見込みの失敗に上限がない";
    case "unknown":
      return "頻度を入れた障害について、1 回の影響が分からない。その障害だけを起こす場面と、障害のない場面が要る";
  }
}

/** 場面の説明。添字の場面が `spec` になければ、番号だけを返す。 */
export function scenarioLabel(spec: Spec, index: number): string {
  const scenario = spec.scenarios[index];
  if (scenario === undefined) {
    return `場面 ${count(index)}`;
  }
  const faults =
    scenario.faults.length === 0
      ? "障害なし"
      : scenario.faults
          .map((fault) => timedFaultLabel(fault, wordsOf(spec)))
          .join("、");
  return `${loadLabel(scenario.load)} ${loadRate(spec, scenario.load)}、${faults}`;
}

function allowanceText(allowance: IncidentAllowance): string {
  switch (allowance.kind) {
    case "baselineOverBudget":
      return `障害がなくても ${share(allowance.failed, allowance.arrivals)} が失敗し、予算を超える`;
    case "doesNotRecover":
      return `${count(allowance.observed_seconds)} 秒観測しても回復しない`;
    case "cutShort":
      return `${count(allowance.observed_seconds)} 秒で打ち切った。障害のあと 240 秒を見届けられず、回復したかどうかは分からない`;
    case "faultNotReached":
      return `${count(allowance.observed_seconds)} 秒では障害の時刻に届かなかった`;
    case "unlimited":
      return "何回でも許容できる (損失 0 件)";
    case "atMost":
      return `期間に ${count(allowance.times)} 回まで (1 回の損失 ${count(allowance.lost)} 件、回復まで ${decimal(allowance.recovered_after, 1)} 秒)`;
  }
}

/** 割合を、0 でない桁が 2 つ見えるパーセントにする。0.0006 は `0.06%`、0.068 は `6.8%`。 */
function smallPercent(ratio: number): string {
  return `${String(Number((ratio * 100).toPrecision(2)))}%`;
}

/** 観測では見えなくても、構成が長く続くと満たせない理由。待ち行列の式の答えである。 */
function unsteadyText(reason: Unsteady): string {
  switch (reason.kind) {
    case "overloaded":
      return `負荷 ${decimal(reason.rate, 3)} 件/秒が、処理能力 ${decimal(reason.capacity, 3)} 件/秒以上。待ち行列が伸び続ける (待ち行列の式)`;
    case "timesOut":
      return `長く続くと、少なくとも ${smallPercent(reason.share)} が timeout で失敗する (待ち行列の式)。観測の長さでは見えない`;
    case "tips":
      return `待ち時間がいちど timeout を超えると、再送で負荷が処理能力以上になり、回復しない。期間に ${count(reason.waits)} 件がそこまで待つ見込み (待ち行列の式)`;
    case "slow":
      return `長く続くと、閾値以内に成功するのは多くても ${percent(reason.within)} (待ち行列の式)。観測の長さでは見えない`;
  }
}

export function observedText(observed: Observed): string {
  switch (observed.kind) {
    case "notMeasured":
      return "測れなかった";
    case "steady":
      return `${count(observed.arrivals)} 件のうち ${count(observed.failed)} 件が失敗 (${share(observed.failed, observed.arrivals)})`;
    case "within":
      return `${share(observed.succeeded, observed.arrivals)} が閾値以内 (${count(observed.succeeded)} / ${count(observed.arrivals)} 件)`;
    case "incident":
      return allowanceText(observed.allowance);
    case "unsteady":
      return unsteadyText(observed.reason);
    case "duplicates":
      return `重複 ${count(observed.count)} 件`;
    case "lost":
      return `欠損 ${count(observed.count)} 件`;
    case "completion":
      return `${completionText(observed.completion)}${worstText(observed.worst_fault_times)}`;
  }
}

function completionText(completion: Completion): string {
  switch (completion.kind) {
    case "at":
      return `${clock(completion.time)} に完了`;
    case "afterMaxSeconds":
      return "365 日を過ぎて完了";
    case "never":
      return "完了しない";
  }
}

/** 時刻を変えて試した障害のうち、完了がいちばん遅くなった時刻。試していなければ、何も足さない。 */
function worstText(times: readonly number[]): string {
  return times.length === 0
    ? ""
    : `。いちばん遅くなる障害の時刻は ${times.map(clock).join(" と ")} (同じ遅さなら早いほう)`;
}

export type Pair = { readonly label: string; readonly value: string };

/** 計算した根拠を、名前と値の組にする。 */
export function computedPair(
  evidence: Extract<Evidence, { kind: "computed" }>,
): Pair {
  const { quantity, value } = evidence;
  switch (quantity.kind) {
    case "capacityAfterCrashes":
      return {
        label: "App が止まったあとの処理能力",
        value: `${count(value)} 件/秒`,
      };
    case "errorBudgetSeconds":
      return {
        label: "止まっていてよい時間",
        value: `${decimal(value / 60, 2)} 分`,
      };
    case "errorBudgetItems":
      return {
        label: `失敗してよい件数 (${loadLabel(quantity.load)})`,
        value: `${count(value)} 件`,
      };
    case "recoveryMargin":
      return {
        label: `回復の余裕 (${loadLabel(quantity.load)})`,
        value: `${count(value)} 件/秒`,
      };
  }
}

/** 見積もりのまとめ。場面の件数のあとに添える。見積もりがなければ、何も添えない。 */
function estimated(finding: Finding): string {
  const estimates = finding.evidence.flatMap((evidence) =>
    evidence.kind === "estimated" ? [evidence] : [],
  );
  const verdicts = estimates.map(({ verdict }) => verdict);
  if (verdicts.length === 0) {
    return "";
  }
  // 到着が続く構成はエラーバジェットと、batch は目標の割合と比べる。
  const onTime = estimates.some(({ estimate }) => estimate.kind === "onTime");
  if (verdicts.includes("notMet")) {
    return onTime ? "、見積もりは目標に届かない" : "、見積もりは予算を超える";
  }
  if (verdicts.includes("undetermined")) {
    return "、見積もりは出せない";
  }
  return onTime ? "、見積もりは目標を満たす" : "、見積もりは予算に入る";
}

/**
 * 検査の結果の文。
 *
 * 検査器は、処理役の番号の付け替えで移り合う状態を、1 つと数える (ADR-0045)。状態の数を書く文には、そのことを添える。
 */
export function checkedText(outcome: CheckOutcome, words: Words): string {
  const { processor_crashes: crashes, store_failures: failures } =
    outcome.bounds;
  const bounds = `停止 ${count(crashes)} 回、${words.store} の障害 ${count(failures)} 回までの範囲で`;
  const merged = `${words.processor} の番号だけが違う状態は、1 つと数える。`;
  switch (outcome.kind) {
    case "holds":
      return `${bounds} ${count(outcome.states)} 状態をすべて調べた。違反はない。${merged}`;
    case "violated":
      return `${bounds}、${count(outcome.trace.length)} 手の反例がある。`;
    case "limitReached":
      return `${bounds} ${count(outcome.states)} 状態まで調べて打ち切った。違反は見つかっていない。${merged}`;
  }
}

export function actionText(action: Action, words: Words): string {
  const { sender, item, attempt, processor, store, ack } = words;
  switch (action.kind) {
    case "dispatch":
      return `${item} ${count(action.item)} を${attempt}する`;
    case "giveUp":
      return `${sender} が ${item} ${count(action.item)} をあきらめる`;
    case "start":
      return `${processor} ${count(action.processor)} が${attempt} ${count(action.attempt)} の処理を始める`;
    case "effect":
      return `${attempt} ${count(action.attempt)} が ${store} に書き込む`;
    case "ack":
      return `${attempt} ${count(action.attempt)} が ${ack}`;
    case "crash":
      return `${processor} ${count(action.processor)} が止まる`;
    case "replicate":
      return `${item} ${count(action.item)} の書き込みが複製に届く`;
    case "storeFail":
      return `${store} の応答中の node が失われる`;
    case "storeRecover":
      return "残った node が応答を始める";
  }
}

function assumptionLabel(kind: Assumption["kind"], words: Words): string {
  switch (kind) {
    case "timelyTimeouts":
      return `timeout は、${words.attempt}が失われたときだけ起きる`;
    case "restoredBetweenIncidents":
      return "障害と障害のあいだに、構成が元に戻る";
  }
}

/** 仮定と、それを試した結果。 */
export function assumptionStatus(spec: Spec, assumption: Assumption): Status {
  const label = assumptionLabel(assumption.kind, wordsOf(spec));
  const { tested } = assumption;
  switch (tested.kind) {
    case "held":
      return {
        status: "success",
        label: `${label}。走らせた場面では破れなかった。`,
      };
    case "broken":
      return {
        status: "warning",
        label: `${label}。「${scenarioLabel(spec, tested.scenario)}」で ${count(tested.times)} 回破れた。`,
      };
    case "notTested":
      return { status: "info", label: `${label}。試していない。` };
  }
}

/**
 * 一覧の 1 行に出す、根拠の要約。
 *
 * 検査の結果があれば、それを書く。判定を決めるのは検査で、場面の件数は添えるだけだからである。
 */
export function summary(finding: Finding): string {
  const kinds = evidenceKinds(finding).join("、");
  const [first] = finding.evidence;
  if (first?.kind === "checked") {
    return first.outcome.kind === "violated"
      ? `${kinds}: ${count(first.outcome.trace.length)} 手の反例`
      : `${kinds}: ${count(first.outcome.states)} 状態`;
  }
  const scenes = finding.evidence.filter(
    (evidence) => evidence.kind === "simulated",
  );
  if (scenes.length > 0) {
    const failing = scenes.filter(({ verdict }) => verdict === "notMet");
    return `${kinds}: ${count(scenes.length)} 場面のうち ${count(failing.length)} 場面が満たさない${estimated(finding)}`;
  }
  return first?.kind === "computed"
    ? `${kinds}: ${computedPair(first).value}`
    : kinds;
}
