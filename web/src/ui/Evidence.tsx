import Box from "@cloudscape-design/components/box";
import KeyValuePairs from "@cloudscape-design/components/key-value-pairs";
import SpaceBetween from "@cloudscape-design/components/space-between";
import Steps from "@cloudscape-design/components/steps";
import Table from "@cloudscape-design/components/table";
import { count } from "../domain/number";
import {
  type Words,
  actionText,
  assumptionStatus,
  checkedText,
  computedPair,
  estimateLabel,
  estimateText,
  observedText,
  scenarioLabel,
  wordsOf,
} from "../domain/text";
import type { CheckOutcome } from "../generated/CheckOutcome";
import type { Evidence as FindingEvidence } from "../generated/Evidence";
import type { Finding } from "../generated/Finding";
import type { Spec } from "../generated/Spec";
import { StatusLine, Verdict } from "./Verdict";

type Scene = Extract<FindingEvidence, { kind: "simulated" }>;
type Estimated = Extract<FindingEvidence, { kind: "estimated" }>;

function Checked({
  outcome,
  words,
}: {
  readonly outcome: CheckOutcome;
  readonly words: Words;
}) {
  return (
    <SpaceBetween size="xs">
      <Box>{checkedText(outcome, words)}</Box>
      {outcome.kind === "violated" && (
        <Steps
          ariaLabel="反例の手順"
          steps={outcome.trace.map((action, index) => ({
            status: index === outcome.trace.length - 1 ? "error" : "success",
            header: `${count(index + 1)}. ${actionText(action, words)}`,
          }))}
        />
      )}
    </SpaceBetween>
  );
}

function Scenes({
  spec,
  scenes,
}: {
  readonly spec: Spec;
  readonly scenes: readonly Scene[];
}) {
  return (
    <Table
      variant="embedded"
      wrapLines
      ariaLabels={{ tableLabel: "場面ごとの観測" }}
      items={scenes}
      trackBy={({ scenario }) => count(scenario)}
      columnDefinitions={[
        {
          id: "scenario",
          header: "場面",
          cell: ({ scenario }) => scenarioLabel(spec, scenario),
          isRowHeader: true,
        },
        {
          id: "verdict",
          header: "判定",
          cell: ({ verdict }) => <Verdict verdict={verdict} />,
        },
        {
          id: "observed",
          header: "観測 (seed 1 つ)",
          cell: ({ observed }) => observedText(observed),
        },
      ]}
    />
  );
}

/** 障害の頻度からの見積もり。負荷ごとに 1 行。 */
function Estimates({
  spec,
  estimates,
}: {
  readonly spec: Spec;
  readonly estimates: readonly Estimated[];
}) {
  return (
    <Table
      variant="embedded"
      wrapLines
      ariaLabels={{ tableLabel: "障害の頻度からの見積もり" }}
      items={estimates}
      trackBy={({ basis }) => (basis.kind === "load" ? basis.load : basis.kind)}
      columnDefinitions={[
        {
          id: "load",
          header: "見積もりの前提",
          cell: ({ basis }) => estimateLabel(spec, basis),
          isRowHeader: true,
        },
        {
          id: "verdict",
          header: "判定",
          cell: ({ verdict }) => <Verdict verdict={verdict} />,
        },
        {
          id: "estimate",
          header: "見積もり (入力した頻度から)",
          cell: ({ estimate }) => estimateText(estimate),
        },
      ]}
    />
  );
}

/** 所見 1 つの根拠と仮定。`spec` は、その所見を出した構成。 */
export function Evidence({
  spec,
  finding,
}: {
  readonly spec: Spec;
  readonly finding: Finding;
}) {
  const checked = finding.evidence.filter(
    (evidence) => evidence.kind === "checked",
  );
  const computed = finding.evidence.filter(
    (evidence) => evidence.kind === "computed",
  );
  const scenes = finding.evidence.filter(
    (evidence) => evidence.kind === "simulated",
  );
  const estimates = finding.evidence.filter(
    (evidence) => evidence.kind === "estimated",
  );
  return (
    <SpaceBetween size="m">
      {checked.map(({ outcome }) => (
        <Checked key={outcome.kind} outcome={outcome} words={wordsOf(spec)} />
      ))}
      {computed.length > 0 && (
        <KeyValuePairs
          columns={Math.min(computed.length, 3)}
          items={computed.map(computedPair)}
        />
      )}
      {scenes.length > 0 && <Scenes spec={spec} scenes={scenes} />}
      {estimates.length > 0 && <Estimates spec={spec} estimates={estimates} />}
      {finding.assumptions.length > 0 && (
        <SpaceBetween size="xxs">
          <Box variant="awsui-key-label">仮定</Box>
          {finding.assumptions.map((assumption) => {
            const status = assumptionStatus(spec, assumption);
            return <StatusLine key={status.label} {...status} />;
          })}
        </SpaceBetween>
      )}
    </SpaceBetween>
  );
}
