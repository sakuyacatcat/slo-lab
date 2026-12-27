import type { Action } from "../generated/Action";
import type { Assumption } from "../generated/Assumption";
import type { CheckOutcome } from "../generated/CheckOutcome";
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
import type { Verdict } from "../generated/Verdict";
import { count, decimal, percent, share } from "./number";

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
      return `Completion ${count(slo.deadline)} 秒まで`;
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

function faultLabel(fault: Fault): string {
  switch (fault) {
    case "processorCrash":
      return "App 1 台停止";
    case "storeFailure":
      return "DB の障害";
  }
}

function timedFaultLabel({ fault, at }: TimedFault): string {
  switch (at.kind) {
    case "at":
      return `${decimal(at.time, 3)} 秒に ${faultLabel(fault)}`;
    case "sweep":
      return `${faultLabel(fault)} を ${count(at.points)} 通りの時刻で`;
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

/** 場面の説明。添字の場面が `spec` になければ、番号だけを返す。 */
export function scenarioLabel(spec: Spec, index: number): string {
  const scenario = spec.scenarios[index];
  if (scenario === undefined) {
    return `場面 ${count(index)}`;
  }
  const faults =
    scenario.faults.length === 0
      ? "障害なし"
      : scenario.faults.map(timedFaultLabel).join("、");
  return `${loadLabel(scenario.load)} ${loadRate(spec, scenario.load)}、${faults}`;
}

function allowanceText(allowance: IncidentAllowance): string {
  switch (allowance.kind) {
    case "baselineOverBudget":
      return `障害がなくても ${share(allowance.failed, allowance.arrivals)} が失敗し、予算を超える`;
    case "doesNotRecover":
      return `${count(allowance.observed_seconds)} 秒観測しても回復しない`;
    case "faultNotReached":
      return `${count(allowance.observed_seconds)} 秒では障害の時刻に届かなかった`;
    case "unlimited":
      return "何回でも許容できる (損失 0 件)";
    case "atMost":
      return `期間に ${count(allowance.times)} 回まで (1 回の損失 ${count(allowance.lost)} 件、回復まで ${decimal(allowance.recovered_after, 1)} 秒)`;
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
    case "completion":
      break;
  }
  const { completion } = observed;
  switch (completion.kind) {
    case "at":
      return `${count(completion.time)} 秒に完了`;
    case "afterMaxSeconds":
      return "365 日を過ぎて完了";
    case "never":
      return "完了しない";
  }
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

export function checkedText(outcome: CheckOutcome): string {
  const { processor_crashes: crashes, store_failures: failures } =
    outcome.bounds;
  const bounds = `停止 ${count(crashes)} 回、DB の障害 ${count(failures)} 回までの範囲で`;
  switch (outcome.kind) {
    case "holds":
      return `${bounds} ${count(outcome.states)} 状態をすべて調べた。違反はない。`;
    case "violated":
      return `${bounds}、${count(outcome.trace.length)} 手の反例がある。`;
    case "limitReached":
      return `${bounds} ${count(outcome.states)} 状態まで調べて打ち切った。違反は見つかっていない。`;
  }
}

export function actionText(action: Action): string {
  switch (action.kind) {
    case "dispatch":
      return `request ${count(action.item)} を送信する`;
    case "giveUp":
      return `client が request ${count(action.item)} をあきらめる`;
    case "start":
      return `App ${count(action.processor)} が送信 ${count(action.attempt)} の処理を始める`;
    case "effect":
      return `送信 ${count(action.attempt)} が DB に書き込む`;
    case "ack":
      return `送信 ${count(action.attempt)} が response を返す`;
    case "crash":
      return `App ${count(action.processor)} が止まる`;
    case "replicate":
      return `request ${count(action.item)} の書き込みが複製に届く`;
    case "storeFail":
      return "DB の応答中の node が失われる";
    case "storeRecover":
      return "残った node が応答を始める";
  }
}

function assumptionLabel(kind: Assumption["kind"]): string {
  switch (kind) {
    case "timelyTimeouts":
      return "timeout は、送信が失われたときだけ起きる";
    case "restoredBetweenIncidents":
      return "障害と障害のあいだに、構成が元に戻る";
  }
}

/** 仮定と、それを試した結果。 */
export function assumptionStatus(spec: Spec, assumption: Assumption): Status {
  const label = assumptionLabel(assumption.kind);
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

/** 一覧の 1 行に出す、根拠の要約。 */
export function summary(finding: Finding): string {
  const kinds = evidenceKinds(finding).join("、");
  const scenes = finding.evidence.filter(
    (evidence) => evidence.kind === "simulated",
  );
  if (scenes.length > 0) {
    const failing = scenes.filter(({ verdict }) => verdict === "notMet");
    return `${kinds}: ${count(scenes.length)} 場面のうち ${count(failing.length)} 場面が満たさない`;
  }
  const [first] = finding.evidence;
  switch (first?.kind) {
    case "checked":
      return first.outcome.kind === "violated"
        ? `${kinds}: ${count(first.outcome.trace.length)} 手の反例`
        : `${kinds}: ${count(first.outcome.states)} 状態`;
    case "computed":
      return `${kinds}: ${computedPair(first).value}`;
    case "simulated":
    case undefined:
      return kinds;
  }
}
