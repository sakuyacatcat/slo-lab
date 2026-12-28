import type { Evidence } from "../generated/Evidence";
import type { Finding } from "../generated/Finding";
import type { Verdict } from "../generated/Verdict";

/** 直前の構成からの、所見の違い。 */
export type Change =
  | { readonly kind: "same" }
  | { readonly kind: "verdict"; readonly from: Verdict; readonly to: Verdict }
  /** 判定は同じで、どれかの場面の答えが変わった。 */
  | { readonly kind: "scenes" };

/**
 * 場面の答え。件数や秒数は入れない。対策を変えると、判定に関わらない数はたいてい動くからである。
 */
function answer(evidence: Evidence): string {
  switch (evidence.kind) {
    case "checked":
      return evidence.outcome.kind;
    case "computed":
      return "";
    case "simulated":
      return evidence.observed.kind === "incident"
        ? `${evidence.verdict} ${evidence.observed.allowance.kind}`
        : `${evidence.verdict} ${evidence.observed.kind}`;
    case "estimated":
      return `${evidence.verdict} ${evidence.estimate.kind}`;
  }
}

function changeOf(before: Finding | undefined, after: Finding): Change {
  if (before === undefined) {
    return { kind: "same" };
  }
  if (before.verdict !== after.verdict) {
    return { kind: "verdict", from: before.verdict, to: after.verdict };
  }
  const answers = (finding: Finding) => finding.evidence.map(answer).join("|");
  return answers(before) === answers(after)
    ? { kind: "same" }
    : { kind: "scenes" };
}

/** `after` の所見ごとに、同じ位置の `before` の所見からの違いを返す。 */
export function changes(
  before: readonly Finding[],
  after: readonly Finding[],
): readonly Change[] {
  return after.map((finding, index) => changeOf(before[index], finding));
}
