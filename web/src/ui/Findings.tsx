import Badge from "@cloudscape-design/components/badge";
import Box from "@cloudscape-design/components/box";
import ExpandableSection from "@cloudscape-design/components/expandable-section";
import SpaceBetween from "@cloudscape-design/components/space-between";
import type { Change } from "../domain/change";
import { requirementLabel, summary, verdictStatus } from "../domain/text";
import type { Finding } from "../generated/Finding";
import type { Spec } from "../generated/Spec";
import { Evidence } from "./Evidence";
import { Verdict } from "./Verdict";

/** 所見と、その所見を出した構成。 */
export type Assessed = {
  readonly spec: Spec;
  readonly findings: readonly Finding[];
};

/**
 * 違う所見に付ける印。判定が違えば赤、場面の答えだけが違えば青。
 *
 * 基準があれば基準と、なければ直前の構成と比べている。
 */
function ChangeBadge({
  change,
  compared,
}: {
  readonly change: Change | undefined;
  readonly compared: boolean;
}) {
  switch (change?.kind) {
    case "verdict":
      return (
        <Badge color="red">
          {compared ? "基準と違う" : "判定が変わった"}:{" "}
          {verdictStatus(change.from).label} → {verdictStatus(change.to).label}
        </Badge>
      );
    case "scenes":
      return (
        <Badge color="blue">
          {compared ? "場面の答えが基準と違う" : "場面の答えが変わった"}
        </Badge>
      );
    case "same":
    case undefined:
      return null;
  }
}

/** 基準の判定と、いまの判定を並べる。基準がなければ、いまの判定だけを出す。 */
function Verdicts({
  finding,
  before,
}: {
  readonly finding: Finding;
  readonly before: Finding | undefined;
}) {
  if (before === undefined) {
    return <Verdict verdict={finding.verdict} />;
  }
  return (
    <SpaceBetween size="xs" direction="horizontal" alignItems="center">
      <Box variant="small">基準</Box>
      <Verdict verdict={before.verdict} />
      <Box variant="small">いま</Box>
      <Verdict verdict={finding.verdict} />
    </SpaceBetween>
  );
}

/** 要求ごとの所見。行を開くと、その場に根拠が出る。基準があれば、基準の判定と根拠も出す。 */
export function Findings({
  spec,
  findings,
  changes,
  baseline,
}: Assessed & {
  readonly changes: readonly Change[];
  /** 比べる相手。所見は、同じ位置どうしを比べる。 */
  readonly baseline: Assessed | undefined;
}) {
  return (
    <SpaceBetween size="s">
      {findings.map((finding, index) => {
        const label = requirementLabel(finding.requirement);
        const before = baseline?.findings[index];
        const beforeLabel =
          before === undefined ? label : requirementLabel(before.requirement);
        return (
          <article key={label} aria-label={label}>
            <ExpandableSection
              headerText={label}
              headerDescription={summary(finding)}
              headerActions={
                <SpaceBetween size="xs" direction="horizontal">
                  <ChangeBadge
                    change={changes[index]}
                    compared={baseline !== undefined}
                  />
                  <Verdicts finding={finding} before={before} />
                </SpaceBetween>
              }
            >
              <SpaceBetween size="m">
                <Evidence spec={spec} finding={finding} />
                {baseline !== undefined && before !== undefined && (
                  <ExpandableSection
                    variant="footer"
                    headerText={
                      beforeLabel === label
                        ? "基準の根拠"
                        : `基準の根拠 (${beforeLabel})`
                    }
                  >
                    <Evidence spec={baseline.spec} finding={before} />
                  </ExpandableSection>
                )}
              </SpaceBetween>
            </ExpandableSection>
          </article>
        );
      })}
    </SpaceBetween>
  );
}
