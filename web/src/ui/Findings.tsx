import Badge from "@cloudscape-design/components/badge";
import ExpandableSection from "@cloudscape-design/components/expandable-section";
import SpaceBetween from "@cloudscape-design/components/space-between";
import type { Change } from "../domain/change";
import { requirementLabel, summary, verdictStatus } from "../domain/text";
import type { Finding } from "../generated/Finding";
import type { Spec } from "../generated/Spec";
import { Evidence } from "./Evidence";
import { Verdict } from "./Verdict";

/** 直前の構成から変わった所見に付ける印。判定が変わったら赤、場面の答えだけが変わったら青。 */
function ChangeBadge({ change }: { readonly change: Change | undefined }) {
  switch (change?.kind) {
    case "verdict":
      return (
        <Badge color="red">
          判定が変わった: {verdictStatus(change.from).label} →{" "}
          {verdictStatus(change.to).label}
        </Badge>
      );
    case "scenes":
      return <Badge color="blue">場面の答えが変わった</Badge>;
    case "same":
    case undefined:
      return null;
  }
}

/** 要求ごとの所見。行を開くと、その場に根拠が出る。 */
export function Findings({
  spec,
  findings,
  changes,
}: {
  readonly spec: Spec;
  readonly findings: readonly Finding[];
  readonly changes: readonly Change[];
}) {
  return (
    <SpaceBetween size="s">
      {findings.map((finding, index) => {
        const label = requirementLabel(finding.requirement);
        return (
          <article key={label} aria-label={label}>
            <ExpandableSection
              headerText={label}
              headerDescription={summary(finding)}
              headerActions={
                <SpaceBetween size="xs" direction="horizontal">
                  <ChangeBadge change={changes[index]} />
                  <Verdict verdict={finding.verdict} />
                </SpaceBetween>
              }
            >
              <Evidence spec={spec} finding={finding} />
            </ExpandableSection>
          </article>
        );
      })}
    </SpaceBetween>
  );
}
