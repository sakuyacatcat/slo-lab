// 所見を日本語にする。使い捨てなので、境界の型は確かめない。

export const VERDICT = {
  met: { type: "success", label: "満たす" },
  notMet: { type: "error", label: "満たさない" },
  undetermined: { type: "warning", label: "判定できない" },
};

const percent = (ratio) =>
  `${(ratio * 100).toLocaleString("ja-JP", { maximumFractionDigits: 2 })}%`;
const count = (value) => Math.round(value).toLocaleString("ja-JP");
const share = (part, whole) => percent(part / whole);

export function requirementLabel({ kind, slo }) {
  switch (kind) {
    case "noDuplicateEffect":
      return "二重書き込み禁止";
    case "noLostAckedWork":
      return "データ消失なし";
    case "alwaysCompletable":
      return "受理した仕事を障害で失わない構造";
    case "capacity":
      return "処理能力";
    default:
      break;
  }
  switch (slo.kind) {
    case "availability":
      return `Availability ${percent(slo.objective)} (${count(slo.window / 86400)} 日)`;
    case "latency":
      return `Latency ${count(slo.threshold * 1000)} ms 以内が ${percent(slo.objective)}`;
    default:
      return `Completion ${count(slo.deadline)} 秒まで`;
  }
}

const KIND = { checked: "検査", computed: "計算", simulated: "シミュレーション" };

/** 根拠の種類を、出てきた順に重複なく並べる。 */
export function evidenceKinds(finding) {
  return [...new Set(finding.evidence.map(({ kind }) => KIND[kind]))];
}

const LOAD = { normal: "通常", peak: "ピーク", backlog: "全量" };
const FAULT = { processorCrash: "App 1 台停止", storeFailure: "DB の障害" };

export function scenarioLabel(spec, index) {
  const { load, faults } = spec.scenarios[index];
  const rate = spec.workload[load];
  const what =
    faults.length === 0
      ? "障害なし"
      : faults.map(({ fault, at }) => `${at.time} 秒に ${FAULT[fault]}`).join("、");
  return `${LOAD[load]} ${rate} 件/秒、${what}`;
}

/**
 * 場面ごとの判定。所見は場面ごとの判定を持たないので、エンジンの決まりをここに書き直している。
 * 本物の画面では、エンジンに返させる。
 */
export function sceneVerdict(observed, requirement) {
  const slo = requirement.slo ?? {};
  switch (observed.kind) {
    case "steady":
      return observed.failed / observed.arrivals > 1 - slo.objective ? "notMet" : "met";
    case "within":
      return observed.succeeded / observed.arrivals >= slo.objective ? "met" : "notMet";
    case "completion":
      return observed.completion.kind === "at" && observed.completion.time <= slo.deadline
        ? "met"
        : "notMet";
    case "incident":
      switch (observed.allowance.kind) {
        case "unlimited":
          return "met";
        case "atMost":
          return observed.allowance.times > 0 ? "met" : "notMet";
        case "faultNotReached":
          return "undetermined";
        default:
          return "notMet";
      }
    default:
      return "undetermined";
  }
}

export function observedText(observed) {
  switch (observed.kind) {
    case "steady":
      return `${count(observed.arrivals)} 件のうち ${count(observed.failed)} 件が失敗 (${share(observed.failed, observed.arrivals)})`;
    case "within":
      return `${share(observed.succeeded, observed.arrivals)} が閾値以内 (${count(observed.succeeded)} / ${count(observed.arrivals)} 件)`;
    case "completion":
      return observed.completion.kind === "at"
        ? `${count(observed.completion.time)} 秒に完了`
        : "完了しない";
    case "incident":
      return allowanceText(observed.allowance);
    default:
      return "測れなかった";
  }
}

function allowanceText(allowance) {
  switch (allowance.kind) {
    case "baselineOverBudget":
      return `障害がなくても ${share(allowance.failed, allowance.arrivals)} が失敗し、予算を超える`;
    case "doesNotRecover":
      return `${allowance.observed_seconds} 秒観測しても回復しない`;
    case "faultNotReached":
      return `${allowance.observed_seconds} 秒では障害の時刻に届かなかった`;
    case "unlimited":
      return "何回でも許容できる (損失 0 件)";
    default:
      return `期間に ${count(allowance.times)} 回まで (1 回の損失 ${count(allowance.lost)} 件、回復まで ${allowance.recovered_after} 秒)`;
  }
}

export function computedPair({ quantity, value }) {
  const load = LOAD[quantity.load];
  switch (quantity.kind) {
    case "capacityAfterCrashes":
      return { label: "App が止まったあとの処理能力", value: `${count(value)} 件/秒` };
    case "errorBudgetSeconds":
      return { label: "止まっていてよい時間", value: `${(value / 60).toFixed(2)} 分` };
    case "errorBudgetItems":
      return { label: `失敗してよい件数 (${load})`, value: `${count(value)} 件` };
    default:
      return { label: `回復の余裕 (${load})`, value: `${count(value)} 件/秒` };
  }
}

export function checkedText(outcome) {
  const bounds = `停止 ${outcome.bounds.processor_crashes} 回、DB の障害 ${outcome.bounds.store_failures} 回まで`;
  switch (outcome.kind) {
    case "holds":
      return `${bounds}の範囲で ${count(outcome.states)} 状態をすべて調べた。違反はない。`;
    case "violated":
      return `${bounds}の範囲で、${outcome.trace.length} 手の反例がある。`;
    default:
      return `${bounds}の範囲で ${count(outcome.states)} 状態まで調べて打ち切った。違反は見つかっていない。`;
  }
}

export function actionText(action) {
  switch (action.kind) {
    case "dispatch":
      return `request ${action.item} を送信する`;
    case "giveUp":
      return `client が request ${action.item} をあきらめる`;
    case "start":
      return `App ${action.processor} が送信 ${action.attempt} の処理を始める`;
    case "effect":
      return `送信 ${action.attempt} が DB に書き込む`;
    case "ack":
      return `送信 ${action.attempt} が response を返す`;
    case "crash":
      return `App ${action.processor} が止まる`;
    case "replicate":
      return `request ${action.item} の書き込みが複製に届く`;
    case "storeFail":
      return "DB の応答中の node が失われる";
    default:
      return "残った node が応答を始める";
  }
}

const ASSUMPTION = {
  timelyTimeouts: "timeout は、送信が失われたときだけ起きる",
  restoredBetweenIncidents: "障害と障害のあいだに、構成が元に戻る",
};

export function assumptionStatus(spec, { kind, tested }) {
  const label = ASSUMPTION[kind];
  switch (tested.kind) {
    case "held":
      return { type: "success", text: `${label}。走らせた場面では破れなかった。` };
    case "broken":
      return {
        type: "warning",
        text: `${label}。「${scenarioLabel(spec, tested.scenario)}」で ${count(tested.times)} 回破れた。`,
      };
    default:
      return { type: "info", text: `${label}。試していない。` };
  }
}

/** 一覧の 1 行に出す、根拠の要約。 */
export function summary(finding) {
  const [first] = finding.evidence;
  if (first.kind === "checked") {
    return first.outcome.kind === "violated"
      ? `${first.outcome.trace.length} 手の反例`
      : `${count(first.outcome.states)} 状態`;
  }
  if (finding.requirement.kind === "capacity") {
    return computedPair(first).value;
  }
  const scenes = finding.evidence.filter(({ kind }) => kind === "simulated");
  const failing = scenes.filter(
    ({ observed }) => sceneVerdict(observed, finding.requirement) === "notMet",
  );
  return `${scenes.length} 場面のうち ${failing.length} 場面が満たさない`;
}
