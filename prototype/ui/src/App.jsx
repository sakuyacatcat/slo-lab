import AppLayout from "@cloudscape-design/components/app-layout";
import Box from "@cloudscape-design/components/box";
import ContentLayout from "@cloudscape-design/components/content-layout";
import Header from "@cloudscape-design/components/header";
import SegmentedControl from "@cloudscape-design/components/segmented-control";
import SplitPanel from "@cloudscape-design/components/split-panel";
import { useState } from "react";
import { Evidence } from "./Evidence.jsx";
import { Inputs } from "./Inputs.jsx";
import data from "./findings.json";
import { CardsBelow, ListWithPanel, SideBySide } from "./layouts.jsx";
import { requirementLabel } from "./text.js";

const LAYOUTS = [
  { id: "a", text: "A: 左右に分ける" },
  { id: "b", text: "B: 上に構成、下にカード" },
  { id: "c", text: "C: 一覧と下のパネル" },
];

const findingsFor = ({ idempotent, maxAttempts }) => data.variants[`${idempotent}-${maxAttempts}`];

/** 所見ごとに、直前の構成からの違い。同じなら `undefined`。 */
function changesBetween(before, after) {
  return after.map((finding, index) => {
    const previous = before[index];
    if (previous.verdict !== finding.verdict) {
      return { verdict: previous.verdict, to: finding.verdict };
    }
    return JSON.stringify(previous) === JSON.stringify(finding) ? undefined : {};
  });
}

export function App() {
  const [layout, setLayout] = useState("a");
  const [countermeasures, setCountermeasures] = useState({ idempotent: true, maxAttempts: 2 });
  const [previous, setPrevious] = useState(countermeasures);
  const [selected, setSelected] = useState(undefined);
  const [panelOpen, setPanelOpen] = useState(true);

  const findings = findingsFor(countermeasures);
  const changes = changesBetween(findingsFor(previous), findings);
  const inputs = {
    spec: data.spec,
    countermeasures,
    onChange: (next) => {
      setPrevious(countermeasures);
      setCountermeasures(next);
    },
  };
  const shared = { spec: data.spec, findings, changes, inputs, selected, onSelect: setSelected };
  const chosen = findings[selected];

  return (
    <AppLayout
      toolsHide
      navigationHide={layout !== "c"}
      navigationOpen
      onNavigationChange={() => {}}
      navigationWidth={340}
      navigation={
        <Box padding="l">
          <Header variant="h2">構成</Header>
          <Box padding={{ top: "m" }}>
            <Inputs {...inputs} />
          </Box>
        </Box>
      }
      splitPanelOpen={layout === "c" && panelOpen}
      onSplitPanelToggle={({ detail }) => setPanelOpen(detail.open)}
      splitPanel={
        layout === "c" && (
          <SplitPanel header={chosen === undefined ? "根拠" : requirementLabel(chosen.requirement)}>
            {chosen === undefined ? (
              <Box color="text-status-inactive">行を選ぶと、根拠が出る。</Box>
            ) : (
              <Evidence spec={data.spec} finding={chosen} />
            )}
          </SplitPanel>
        )
      }
      content={
        <ContentLayout
          header={
            <Header
              variant="h1"
              description="対策を 1 つ変えると、影響を受ける要求と、その根拠が変わる。所見は、既定の Web の構成をエンジンにかけた本物の応答である。"
              actions={
                <SegmentedControl
                  label="配置の案"
                  selectedId={layout}
                  options={LAYOUTS}
                  onChange={({ detail }) => setLayout(detail.selectedId)}
                />
              }
            >
              SLO Lab: 画面の配置の案
            </Header>
          }
        >
          {layout === "a" && <SideBySide {...shared} />}
          {layout === "b" && <CardsBelow {...shared} />}
          {layout === "c" && <ListWithPanel {...shared} />}
        </ContentLayout>
      }
    />
  );
}
