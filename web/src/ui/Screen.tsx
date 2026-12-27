import Alert from "@cloudscape-design/components/alert";
import AppLayout from "@cloudscape-design/components/app-layout";
import Box from "@cloudscape-design/components/box";
import Button from "@cloudscape-design/components/button";
import Container from "@cloudscape-design/components/container";
import ContentLayout from "@cloudscape-design/components/content-layout";
import Grid from "@cloudscape-design/components/grid";
import Header from "@cloudscape-design/components/header";
import Link from "@cloudscape-design/components/link";
import SpaceBetween from "@cloudscape-design/components/space-between";
import StatusIndicator from "@cloudscape-design/components/status-indicator";
import type { ReactNode } from "react";
import type { Change } from "../domain/change";
import type { WebDraft } from "../domain/webForm";
import type { Finding } from "../generated/Finding";
import type { Spec } from "../generated/Spec";
import { Diagram } from "./Diagram";
import { Findings } from "./Findings";
import { type FieldErrors, Inputs } from "./Inputs";

/** 入力欄に結び付かない誤り。場所と文。 */
export type Problem = { readonly path: string; readonly text: string };

export type ScreenProps = {
  /** 構成図に描く構成。まだ読み込んでいなければ `undefined`。 */
  readonly spec: Spec | undefined;
  /** Web テンプレートの形でない構成には、入力欄を出せない。 */
  readonly draft: WebDraft | undefined;
  readonly fieldErrors: FieldErrors;
  readonly problems: readonly Problem[];
  /** 所見と、その所見を出した構成。 */
  readonly assessed:
    { readonly spec: Spec; readonly findings: readonly Finding[] } | undefined;
  readonly changes: readonly Change[];
  readonly busy: boolean;
  /** 画面全体を止める知らせ。URL の構成が読めない、エンジンが止まった、など。 */
  readonly notice: string | undefined;
  readonly onChange: (draft: WebDraft) => void;
  readonly onReset: () => void;
};

/** 構成の列。根拠を開いて下に送っても、画面に留まる。 */
function Sticky({ children }: { readonly children: ReactNode }) {
  return (
    <div
      style={{
        position: "sticky",
        top: 16,
        maxHeight: "calc(100vh - 32px)",
        overflowY: "auto",
      }}
    >
      {children}
    </div>
  );
}

function Requirements({
  assessed,
  changes,
  busy,
  stale,
}: Pick<ScreenProps, "assessed" | "changes" | "busy"> & {
  readonly stale: boolean;
}) {
  return (
    <Container
      header={
        <Header
          variant="h2"
          actions={
            busy ? (
              <StatusIndicator type="loading">計算している</StatusIndicator>
            ) : (
              stale && (
                <StatusIndicator type="warning">
                  入力を直すまで、前の構成の結果を出している
                </StatusIndicator>
              )
            )
          }
        >
          要求
        </Header>
      }
    >
      {assessed === undefined ? (
        <Box color="text-status-inactive">まだ結果がない。</Box>
      ) : (
        <Findings
          spec={assessed.spec}
          findings={assessed.findings}
          changes={changes}
        />
      )}
    </Container>
  );
}

/** 画面の全体。左から、構成の入力、構成図、要求ごとの所見を並べる。 */
export function Screen(props: ScreenProps) {
  const { spec, draft, fieldErrors, problems, notice } = props;
  const stale = problems.length > 0 || Object.keys(fieldErrors).length > 0;
  return (
    <AppLayout
      toolsHide
      navigationHide
      content={
        <ContentLayout
          header={
            <Header
              variant="h1"
              description="対策を 1 つ変えると、影響を受ける要求と、その根拠が変わる。この画面の URL を渡すと、同じ構成を開ける。"
              actions={
                <SpaceBetween
                  size="m"
                  direction="horizontal"
                  alignItems="center"
                >
                  <Link href="licenses.txt" external>
                    ライセンス
                  </Link>
                  <Button onClick={props.onReset}>既定の構成に戻す</Button>
                </SpaceBetween>
              }
            >
              SLO Lab
            </Header>
          }
        >
          <SpaceBetween size="l">
            {notice !== undefined && <Alert type="error">{notice}</Alert>}
            {problems.length > 0 && (
              <Alert type="error" header="この構成は検証を通らない">
                <SpaceBetween size="xxs">
                  {problems.map(({ path, text }) => (
                    <Box key={path}>
                      <Box variant="code">{path}</Box> {text}
                    </Box>
                  ))}
                </SpaceBetween>
              </Alert>
            )}
            <Grid
              gridDefinition={[
                { colspan: { default: 12, s: 6, m: 4 } },
                { colspan: { default: 12, s: 6, m: 3 } },
                { colspan: { default: 12, m: 5 } },
              ]}
            >
              <Sticky>
                <Container header={<Header variant="h2">構成</Header>}>
                  {draft === undefined ? (
                    <Box color="text-status-inactive">
                      {spec === undefined
                        ? "構成を読み込んでいる。"
                        : "この構成は Web テンプレートの形ではないので、入力欄を出せない。"}
                    </Box>
                  ) : (
                    <Inputs
                      draft={draft}
                      errors={fieldErrors}
                      onChange={props.onChange}
                    />
                  )}
                </Container>
              </Sticky>
              <Sticky>
                <Container header={<Header variant="h2">構成の概要</Header>}>
                  {spec !== undefined && <Diagram spec={spec} />}
                </Container>
              </Sticky>
              <Requirements
                assessed={props.assessed}
                changes={props.changes}
                busy={props.busy}
                stale={stale}
              />
            </Grid>
          </SpaceBetween>
        </ContentLayout>
      }
    />
  );
}
