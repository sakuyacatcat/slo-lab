import Badge from "@cloudscape-design/components/badge";
import Box from "@cloudscape-design/components/box";
import Cards from "@cloudscape-design/components/cards";
import Container from "@cloudscape-design/components/container";
import ExpandableSection from "@cloudscape-design/components/expandable-section";
import Grid from "@cloudscape-design/components/grid";
import Header from "@cloudscape-design/components/header";
import SpaceBetween from "@cloudscape-design/components/space-between";
import Table from "@cloudscape-design/components/table";
import { Evidence, Verdict } from "./Evidence.jsx";
import { Inputs } from "./Inputs.jsx";
import { VERDICT, evidenceKinds, requirementLabel, summary } from "./text.js";

/** 直前の構成から変わった所見に付ける印。`short` は、幅の狭い表の列に置くときの短い形。 */
export function Change({ change, short = false }) {
  if (change === undefined) {
    return null;
  }
  if (change.verdict === undefined) {
    return <Badge color="blue">根拠が変わった</Badge>;
  }
  const moved = `${VERDICT[change.verdict].label} → ${VERDICT[change.to].label}`;
  return <Badge color="red">{short ? moved : `判定が変わった: ${moved}`}</Badge>;
}

/** A。左に構成、右に要求。行を開くと、その場に根拠が出る。 */
export function SideBySide({ spec, findings, changes, inputs }) {
  return (
    <Grid gridDefinition={[{ colspan: { default: 12, s: 4 } }, { colspan: { default: 12, s: 8 } }]}>
      <Container header={<Header variant="h2">構成</Header>}>
        <Inputs {...inputs} />
      </Container>
      <Container header={<Header variant="h2">要求</Header>}>
        <SpaceBetween size="s">
          {findings.map((finding, index) => (
            <ExpandableSection
              key={index}
              headerText={requirementLabel(finding.requirement)}
              headerDescription={`${evidenceKinds(finding).join("、")}: ${summary(finding)}`}
              headerActions={
                <SpaceBetween size="xs" direction="horizontal">
                  <Change change={changes[index]} />
                  <Verdict verdict={finding.verdict} />
                </SpaceBetween>
              }
            >
              <Evidence spec={spec} finding={finding} />
            </ExpandableSection>
          ))}
        </SpaceBetween>
      </Container>
    </Grid>
  );
}

/** B。上に構成を横に並べ、下に要求をカードで並べる。選んだカードの根拠を、その下に出す。 */
export function CardsBelow({ spec, findings, changes, inputs, selected, onSelect }) {
  const items = findings.map((finding, index) => ({ finding, index }));
  const chosen = items[selected];
  return (
    <SpaceBetween size="l">
      <Container header={<Header variant="h2">構成</Header>}>
        <Inputs {...inputs} direction="horizontal" />
      </Container>
      <Header variant="h2">要求</Header>
      <Cards
        items={items}
        trackBy="index"
        selectionType="single"
        selectedItems={chosen === undefined ? [] : [chosen]}
        onSelectionChange={({ detail }) => onSelect(detail.selectedItems[0].index)}
        entireCardClickable
        cardsPerRow={[{ cards: 1 }, { minWidth: 600, cards: 2 }, { minWidth: 900, cards: 3 }]}
        cardDefinition={{
          header: ({ finding }) => requirementLabel(finding.requirement),
          sections: [
            { id: "verdict", content: ({ finding }) => <Verdict verdict={finding.verdict} /> },
            {
              id: "summary",
              header: "根拠",
              content: ({ finding }) => `${evidenceKinds(finding).join("、")}: ${summary(finding)}`,
            },
            { id: "change", content: ({ index }) => <Change change={changes[index]} /> },
          ],
        }}
      />
      <Container
        header={
          <Header variant="h2">
            {chosen === undefined ? "根拠" : requirementLabel(chosen.finding.requirement)}
          </Header>
        }
      >
        {chosen === undefined ? (
          <Box color="text-status-inactive">カードを選ぶと、根拠が出る。</Box>
        ) : (
          <Evidence spec={spec} finding={chosen.finding} />
        )}
      </Container>
    </SpaceBetween>
  );
}

/** C。要求の一覧が主役。構成は左の引き出し、根拠は下のパネルに出す。 */
export function ListWithPanel({ findings, changes, selected, onSelect }) {
  const items = findings.map((finding, index) => ({ finding, index }));
  return (
    <Table
      header={<Header variant="h2">要求</Header>}
      items={items}
      trackBy="index"
      selectionType="single"
      selectedItems={items[selected] === undefined ? [] : [items[selected]]}
      onSelectionChange={({ detail }) => onSelect(detail.selectedItems[0].index)}
      onRowClick={({ detail }) => onSelect(detail.item.index)}
      columnDefinitions={[
        {
          id: "requirement",
          header: "要求",
          cell: ({ finding }) => requirementLabel(finding.requirement),
        },
        {
          id: "verdict",
          header: "判定",
          cell: ({ finding }) => <Verdict verdict={finding.verdict} />,
        },
        {
          id: "kinds",
          header: "根拠の種類",
          cell: ({ finding }) => evidenceKinds(finding).join("、"),
        },
        { id: "summary", header: "根拠", cell: ({ finding }) => summary(finding) },
        {
          id: "change",
          header: "直前との違い",
          cell: ({ index }) => <Change change={changes[index]} short />,
        },
      ]}
    />
  );
}
