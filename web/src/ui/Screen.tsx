import Alert from "@cloudscape-design/components/alert";
import AppLayout from "@cloudscape-design/components/app-layout";
import Box from "@cloudscape-design/components/box";
import Button from "@cloudscape-design/components/button";
import Container from "@cloudscape-design/components/container";
import ContentLayout from "@cloudscape-design/components/content-layout";
import Grid from "@cloudscape-design/components/grid";
import Header from "@cloudscape-design/components/header";
import Link from "@cloudscape-design/components/link";
import SegmentedControl from "@cloudscape-design/components/segmented-control";
import SpaceBetween from "@cloudscape-design/components/space-between";
import StatusIndicator from "@cloudscape-design/components/status-indicator";
import type { ReactNode } from "react";
import type { Change } from "../domain/change";
import type { BatchDraft } from "../domain/batchForm";
import type { WebDraft } from "../domain/webForm";
import type { Spec } from "../generated/Spec";
import { type BatchFieldErrors, BatchInputs } from "./BatchInputs";
import { Diagram } from "./Diagram";
import { type Assessed, Findings } from "./Findings";
import { type FieldErrors, Inputs } from "./Inputs";
import { Scenes } from "./Scenes";

/** 入力欄を持つ構成の種類。 */
export type Template = "web" | "batch";

const TEMPLATES: readonly { readonly id: Template; readonly text: string }[] = [
  { id: "web", text: "Web" },
  { id: "batch", text: "batch" },
];

/** いまの構成の入力欄。テンプレートごとに、中身と誤りの形が違う。 */
export type Form =
  | {
      readonly kind: "web";
      readonly draft: WebDraft;
      readonly errors: FieldErrors;
      /** 場面の中の場所ごとの誤り。 */
      readonly sceneErrors: ReadonlyMap<string, string>;
      readonly onChange: (draft: WebDraft) => void;
    }
  | {
      readonly kind: "batch";
      readonly draft: BatchDraft;
      readonly errors: BatchFieldErrors;
      /** 場面の中の場所ごとの誤り。 */
      readonly sceneErrors: ReadonlyMap<string, string>;
      readonly onChange: (draft: BatchDraft) => void;
    };

/** 比べる相手。固定した時点の構成、所見、入力欄。 */
export type Baseline = Assessed & {
  readonly form:
    | { readonly kind: "web"; readonly draft: WebDraft }
    | { readonly kind: "batch"; readonly draft: BatchDraft }
    | undefined;
};

/** 入力欄に結び付かない誤り。場所と文。 */
export type Problem = { readonly path: string; readonly text: string };

export type ScreenProps = {
  /** 構成図に描く構成。まだ読み込んでいなければ `undefined`。 */
  readonly spec: Spec | undefined;
  /** テンプレートの入力から作った構成でなければ、入力欄を出せない。 */
  readonly form: Form | undefined;
  readonly problems: readonly Problem[];
  /** 所見と、その所見を出した構成。 */
  readonly assessed: Assessed | undefined;
  /** 基準があれば基準との、なければ直前の構成との違い。 */
  readonly changes: readonly Change[];
  /** 比べる相手。固定していなければ `undefined`。 */
  readonly baseline: Baseline | undefined;
  /** いまの所見を基準にできる。所見が出ていて、入力に誤りがないときである。 */
  readonly canPin: boolean;
  readonly busy: boolean;
  /** 画面全体を止める知らせ。URL の構成が読めない、エンジンが止まった、など。 */
  readonly notice: string | undefined;
  /** 画面は止めない知らせ。URL の基準が読めなかった、など。 */
  readonly warning: string | undefined;
  /** テンプレートが選ばれた。その既定の構成を開く。 */
  readonly onTemplate: (template: Template) => void;
  readonly onReset: () => void;
  /** いまの所見の構成を、比べる相手にする。 */
  readonly onPin: () => void;
  /** 比べるのをやめる。 */
  readonly onUnpin: () => void;
};

/** 入力欄。基準が同じテンプレートの入力欄を持っていれば、違う欄の下に基準の値を出す。 */
function Fields({
  form,
  before,
}: {
  readonly form: Form;
  readonly before: Baseline["form"];
}) {
  switch (form.kind) {
    case "web": {
      const baseline = before?.kind === "web" ? before.draft : undefined;
      return (
        <SpaceBetween size="l">
          <Inputs
            draft={form.draft}
            errors={form.errors}
            baseline={baseline}
            onChange={form.onChange}
          />
          <Scenes
            template="web"
            draft={form.draft.scenes}
            errors={form.sceneErrors}
            baseline={baseline?.scenes}
            onChange={(scenes) => {
              form.onChange({ ...form.draft, scenes });
            }}
          />
        </SpaceBetween>
      );
    }
    case "batch": {
      const baseline = before?.kind === "batch" ? before.draft : undefined;
      return (
        <SpaceBetween size="l">
          <BatchInputs
            draft={form.draft}
            errors={form.errors}
            baseline={baseline}
            onChange={form.onChange}
          />
          <Scenes
            template="batch"
            draft={form.draft.scenes}
            errors={form.sceneErrors}
            baseline={baseline?.scenes}
            onChange={(scenes) => {
              form.onChange({ ...form.draft, scenes });
            }}
          />
        </SpaceBetween>
      );
    }
  }
}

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
  baseline,
  busy,
  stale,
}: Pick<ScreenProps, "assessed" | "changes" | "baseline" | "busy"> & {
  readonly stale: boolean;
}) {
  return (
    <Container
      header={
        <Header
          variant="h2"
          description={
            baseline !== undefined &&
            "基準と比べている。違う入力の下には、基準の値が出る。"
          }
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
          baseline={baseline}
        />
      )}
    </Container>
  );
}

/** 画面の全体。左から、構成の入力、構成図、要求ごとの所見を並べる。 */
export function Screen(props: ScreenProps) {
  const { spec, form, problems, notice, warning, baseline } = props;
  const stale =
    problems.length > 0 ||
    Object.keys(form?.errors ?? {}).length > 0 ||
    (form?.sceneErrors.size ?? 0) > 0;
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
                  {baseline !== undefined && (
                    <Button onClick={props.onUnpin}>基準を外す</Button>
                  )}
                  <Button disabled={!props.canPin} onClick={props.onPin}>
                    いまの構成を基準にする
                  </Button>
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
            {warning !== undefined && <Alert type="warning">{warning}</Alert>}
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
                <Container
                  header={
                    <Header
                      variant="h2"
                      actions={
                        <SegmentedControl
                          label="テンプレート"
                          selectedId={form?.kind ?? null}
                          options={[...TEMPLATES]}
                          onChange={({ detail }) => {
                            const chosen = TEMPLATES.find(
                              ({ id }) => id === detail.selectedId,
                            );
                            if (chosen !== undefined) {
                              props.onTemplate(chosen.id);
                            }
                          }}
                        />
                      }
                    >
                      構成
                    </Header>
                  }
                >
                  {form === undefined ? (
                    <Box color="text-status-inactive">
                      {spec === undefined
                        ? "構成を読み込んでいる。"
                        : "この構成は、テンプレートの入力から作ったものではないので、入力欄を出せない。"}
                    </Box>
                  ) : (
                    <Fields form={form} before={baseline?.form} />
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
                baseline={baseline}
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
