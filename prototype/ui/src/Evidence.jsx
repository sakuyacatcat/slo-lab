import Box from "@cloudscape-design/components/box";
import KeyValuePairs from "@cloudscape-design/components/key-value-pairs";
import SpaceBetween from "@cloudscape-design/components/space-between";
import StatusIndicator from "@cloudscape-design/components/status-indicator";
import Steps from "@cloudscape-design/components/steps";
import Table from "@cloudscape-design/components/table";
import {
  VERDICT,
  actionText,
  assumptionStatus,
  checkedText,
  computedPair,
  observedText,
  scenarioLabel,
  sceneVerdict,
} from "./text.js";

export function Verdict({ verdict }) {
  const { type, label } = VERDICT[verdict];
  return <StatusIndicator type={type}>{label}</StatusIndicator>;
}

function Checked({ outcome }) {
  return (
    <SpaceBetween size="xs">
      <Box>{checkedText(outcome)}</Box>
      {outcome.kind === "violated" && (
        <Steps
          ariaLabel="反例の手順"
          steps={outcome.trace.map((action, index) => ({
            status: index === outcome.trace.length - 1 ? "error" : "success",
            header: `${index + 1}. ${actionText(action)}`,
          }))}
        />
      )}
    </SpaceBetween>
  );
}

function Scenes({ spec, finding, scenes }) {
  return (
    <Table
      variant="embedded"
      items={scenes}
      trackBy="scenario"
      columnDefinitions={[
        {
          id: "scenario",
          header: "場面",
          cell: ({ scenario }) => scenarioLabel(spec, scenario),
        },
        {
          id: "verdict",
          header: "判定",
          cell: ({ observed }) => <Verdict verdict={sceneVerdict(observed, finding.requirement)} />,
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

/** 所見 1 つの根拠と仮定。3 つの配置が同じものを使う。 */
export function Evidence({ spec, finding }) {
  const of = (kind) => finding.evidence.filter((evidence) => evidence.kind === kind);
  const [checked, computed, simulated] = ["checked", "computed", "simulated"].map(of);
  return (
    <SpaceBetween size="m">
      {checked.map(({ outcome }) => (
        <Checked key="checked" outcome={outcome} />
      ))}
      {computed.length > 0 && (
        <KeyValuePairs columns={Math.min(computed.length, 3)} items={computed.map(computedPair)} />
      )}
      {simulated.length > 0 && <Scenes spec={spec} finding={finding} scenes={simulated} />}
      {finding.assumptions.length > 0 && (
        <SpaceBetween size="xxs">
          <Box variant="awsui-key-label">仮定</Box>
          {finding.assumptions.map((assumption, index) => {
            const { type, text } = assumptionStatus(spec, assumption);
            return (
              <StatusIndicator key={index} type={type}>
                {text}
              </StatusIndicator>
            );
          })}
        </SpaceBetween>
      )}
    </SpaceBetween>
  );
}
