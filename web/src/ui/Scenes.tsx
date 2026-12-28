import Box from "@cloudscape-design/components/box";
import Button from "@cloudscape-design/components/button";
import ColumnLayout from "@cloudscape-design/components/column-layout";
import ExpandableSection from "@cloudscape-design/components/expandable-section";
import FormField from "@cloudscape-design/components/form-field";
import Input from "@cloudscape-design/components/input";
import Select from "@cloudscape-design/components/select";
import SpaceBetween from "@cloudscape-design/components/space-between";
import StatusIndicator from "@cloudscape-design/components/status-indicator";
import Toggle from "@cloudscape-design/components/toggle";
import { useState } from "react";
import { count } from "../domain/number";
import {
  type FaultDraft,
  NEW_FAULT,
  type SceneDraft,
  type ScenesDraft,
  type When,
  sameScenes,
  scenePath,
} from "../domain/scenes";

/** 構成の種類ごとの言葉。処理役、保存先、場面の負荷の選び方。 */
const WORDS = {
  web: { processor: "App", store: "DB" },
  batch: { processor: "Worker", store: "Storage" },
} as const;

type Template = keyof typeof WORDS;

const LOADS: readonly {
  readonly value: SceneDraft["load"];
  readonly label: string;
}[] = [
  { value: "normal", label: "通常の到着率" },
  { value: "peak", label: "ピークの到着率" },
];

const WHENS: readonly { readonly value: When; readonly label: string }[] = [
  { value: "at", label: "決めた時刻に起こす" },
  { value: "sweep", label: "時刻を変えて試す" },
];

function faultOptions(template: Template) {
  const { processor, store } = WORDS[template];
  const options: readonly {
    readonly value: FaultDraft["fault"];
    readonly label: string;
  }[] = [
    { value: "processorCrash", label: `${processor} 1 台の停止` },
    { value: "storeFailure", label: `${store} の障害` },
  ];
  return options;
}

function replaced<T>(items: readonly T[], index: number, item: T): T[] {
  return items.map((old, at) => (at === index ? item : old));
}

function without<T>(items: readonly T[], index: number): T[] {
  return items.filter((_, at) => at !== index);
}

/** 閉じているときにも見える、場面と上限と頻度のまとめ。 */
function summary(template: Template, draft: ScenesDraft): string {
  const { processor, store } = WORDS[template];
  const objective =
    template === "batch"
      ? `目標は、${draft.onTimePercent}% の実行が間に合うこと。`
      : "";
  const mixed =
    template === "web" && draft.mix
      ? `ピークは、時間の ${draft.peakPercent}%。`
      : "";
  const rates = draft.estimate
    ? ` 見積もる頻度は、${processor} の停止 年 ${draft.crashesPerYear} 回、${store} の障害 年 ${draft.storeFailuresPerYear} 回。${objective}${mixed}`
    : "";
  return `${count(draft.scenes.length)} 場面を走らせる。検査する障害は、${processor} の停止 ${draft.crashes} 回、${store} の障害 ${draft.storeFailures} 回まで。${rates}`;
}

function Fault({
  template,
  fault,
  label,
  name,
  error,
  onChange,
  onRemove,
}: {
  readonly template: Template;
  readonly fault: FaultDraft;
  /** 見出し。「障害 1」。 */
  readonly label: string;
  /** 読み上げに使う名前。「場面 2 の障害 1」。 */
  readonly name: string;
  readonly error: string | undefined;
  readonly onChange: (fault: FaultDraft) => void;
  readonly onRemove: () => void;
}) {
  const faults = faultOptions(template);
  const sweep = fault.when === "sweep";
  return (
    <div role="group" aria-label={name}>
      <SpaceBetween size="xxs">
        <SpaceBetween size="s" direction="horizontal" alignItems="center">
          <Box fontWeight="bold">{label}</Box>
          <Button
            variant="inline-link"
            ariaLabel={`障害を消す (${name})`}
            onClick={onRemove}
          >
            障害を消す
          </Button>
        </SpaceBetween>
        <ColumnLayout columns={2} minColumnWidth={130}>
          <FormField label="障害の種類">
            <Select
              selectedOption={
                faults.find(({ value }) => value === fault.fault) ?? null
              }
              options={faults}
              onChange={({ detail }) => {
                const chosen = faults.find(
                  ({ value }) => value === detail.selectedOption.value,
                );
                onChange({ ...fault, fault: chosen?.value ?? fault.fault });
              }}
            />
          </FormField>
          {template === "batch" && (
            <FormField label="時刻の決め方">
              <Select
                selectedOption={
                  WHENS.find(({ value }) => value === fault.when) ?? null
                }
                options={WHENS}
                onChange={({ detail }) => {
                  const chosen = WHENS.find(
                    ({ value }) => value === detail.selectedOption.value,
                  );
                  onChange({ ...fault, when: chosen?.value ?? fault.when });
                }}
              />
            </FormField>
          )}
          <FormField
            label={sweep ? "試す時刻の数 (通り)" : "障害の時刻 (秒)"}
            errorText={error}
          >
            <Input
              type="number"
              inputMode="decimal"
              value={sweep ? fault.points : fault.time}
              onChange={({ detail }) => {
                onChange(
                  sweep
                    ? { ...fault, points: detail.value }
                    : { ...fault, time: detail.value },
                );
              }}
            />
          </FormField>
        </ColumnLayout>
      </SpaceBetween>
    </div>
  );
}

function Scene({
  template,
  scene,
  index,
  errors,
  onChange,
  onRemove,
}: {
  readonly template: Template;
  readonly scene: SceneDraft;
  readonly index: number;
  readonly errors: ReadonlyMap<string, string>;
  readonly onChange: (scene: SceneDraft) => void;
  readonly onRemove: () => void;
}) {
  const name = `場面 ${count(index + 1)}`;
  const wrong = errors.get(scenePath.faults(index));
  return (
    <div
      role="group"
      aria-label={name}
      style={{ borderTop: "1px solid #c6c6cd", paddingTop: 12 }}
    >
      <SpaceBetween size="s">
        <SpaceBetween size="s" direction="horizontal" alignItems="center">
          <Box variant="h3" padding="n">
            {name}
          </Box>
          <Button
            variant="inline-link"
            ariaLabel={`場面を消す (${name})`}
            onClick={onRemove}
          >
            場面を消す
          </Button>
        </SpaceBetween>
        {template === "web" && (
          <FormField label="負荷" errorText={errors.get(scenePath.load(index))}>
            <Select
              selectedOption={
                LOADS.find(({ value }) => value === scene.load) ?? null
              }
              options={LOADS}
              onChange={({ detail }) => {
                const chosen = LOADS.find(
                  ({ value }) => value === detail.selectedOption.value,
                );
                onChange({ ...scene, load: chosen?.value ?? scene.load });
              }}
            />
          </FormField>
        )}
        {scene.faults.length === 0 && (
          <Box color="text-status-inactive">障害なし</Box>
        )}
        {scene.faults.map((fault, at) => (
          <Fault
            // 障害は、並びの順番でしか区別できない。
            key={at}
            template={template}
            fault={fault}
            label={`障害 ${count(at + 1)}`}
            name={`${name}の障害 ${count(at + 1)}`}
            error={
              errors.get(scenePath.at(index, at)) ??
              errors.get(scenePath.points(index, at))
            }
            onChange={(next) => {
              onChange({ ...scene, faults: replaced(scene.faults, at, next) });
            }}
            onRemove={() => {
              onChange({ ...scene, faults: without(scene.faults, at) });
            }}
          />
        ))}
        {wrong !== undefined && (
          <StatusIndicator type="error">{wrong}</StatusIndicator>
        )}
        <Button
          ariaLabel={`障害を足す (${name})`}
          onClick={() => {
            onChange({ ...scene, faults: [...scene.faults, NEW_FAULT] });
          }}
        >
          障害を足す
        </Button>
      </SpaceBetween>
    </div>
  );
}

/**
 * 走らせる場面と、検査する障害の回数の上限の入力欄。
 *
 * 閉じているあいだは、まとめの 1 行だけを出す。誤りがあるあいだは、開いたままにする。
 */
export function Scenes({
  template,
  draft,
  errors,
  baseline,
  onChange,
}: {
  readonly template: Template;
  readonly draft: ScenesDraft;
  /** 場面の中の場所ごとの、下に出す文。場所は、エンジンの誤りと同じ書き方である。 */
  readonly errors: ReadonlyMap<string, string>;
  /** 比べる相手の場面。違えば、そのことを出す。 */
  readonly baseline?: ScenesDraft | undefined;
  readonly onChange: (draft: ScenesDraft) => void;
}) {
  const [open, setOpen] = useState(false);
  const { processor, store } = WORDS[template];
  const differs = baseline !== undefined && !sameScenes(baseline, draft);
  const bound = (
    field:
      | "crashes"
      | "storeFailures"
      | "crashesPerYear"
      | "storeFailuresPerYear"
      | "onTimePercent"
      | "peakPercent",
    label: string,
    path: string,
  ) => (
    <FormField label={label} errorText={errors.get(path)}>
      <Input
        type="number"
        inputMode="decimal"
        value={draft[field]}
        onChange={({ detail }) => {
          onChange({ ...draft, [field]: detail.value });
        }}
      />
    </FormField>
  );
  return (
    <ExpandableSection
      headerText="場面と障害"
      headerDescription={`${summary(template, draft)}${differs ? ` 基準と違う (基準は ${count(baseline.scenes.length)} 場面)。` : ""}`}
      expanded={open || errors.size > 0}
      onChange={({ detail }) => {
        setOpen(detail.expanded);
      }}
    >
      <SpaceBetween size="m">
        <div role="group" aria-label="検査する障害の回数の上限">
          <SpaceBetween size="xs">
            <Box variant="h3" padding="n">
              検査する障害の回数の上限
            </Box>
            <ColumnLayout columns={2} minColumnWidth={130}>
              {bound("crashes", `${processor} の停止 (回)`, scenePath.crashes)}
              {bound(
                "storeFailures",
                `${store} の障害 (回)`,
                scenePath.storeFailures,
              )}
            </ColumnLayout>
          </SpaceBetween>
        </div>
        <div role="group" aria-label="障害の頻度">
          <SpaceBetween size="xs">
            <Box variant="h3" padding="n">
              障害の頻度
            </Box>
            <Toggle
              checked={draft.estimate}
              onChange={({ detail }) => {
                onChange({ ...draft, estimate: detail.checked });
              }}
            >
              {template === "web"
                ? "頻度から Availability を見積もる"
                : "頻度から、期限に間に合う割合を見積もる"}
            </Toggle>
            {draft.estimate && (
              <ColumnLayout columns={2} minColumnWidth={130}>
                {template === "batch" &&
                  bound(
                    "onTimePercent",
                    "間に合う実行の目標 (%)",
                    scenePath.onTime,
                  )}
                {bound(
                  "crashesPerYear",
                  `${processor} の停止 (回/年)`,
                  scenePath.crashesPerYear,
                )}
                {bound(
                  "storeFailuresPerYear",
                  `${store} の障害 (回/年)`,
                  scenePath.storeFailuresPerYear,
                )}
              </ColumnLayout>
            )}
            {draft.estimate && template === "web" && (
              <ColumnLayout columns={2} minColumnWidth={130}>
                <FormField label="通常とピーク">
                  <Toggle
                    checked={draft.mix}
                    onChange={({ detail }) => {
                      onChange({ ...draft, mix: detail.checked });
                    }}
                  >
                    時間の割合で混ぜる
                  </Toggle>
                </FormField>
                {draft.mix &&
                  bound(
                    "peakPercent",
                    "ピークが占める時間 (%)",
                    scenePath.peakShare,
                  )}
              </ColumnLayout>
            )}
          </SpaceBetween>
        </div>
        {draft.scenes.map((scene, index) => (
          <Scene
            // 場面は、並びの順番でしか区別できない。
            key={index}
            template={template}
            scene={scene}
            index={index}
            errors={errors}
            onChange={(next) => {
              onChange({
                ...draft,
                scenes: replaced(draft.scenes, index, next),
              });
            }}
            onRemove={() => {
              onChange({ ...draft, scenes: without(draft.scenes, index) });
            }}
          />
        ))}
        <Button
          onClick={() => {
            onChange({
              ...draft,
              scenes: [
                ...draft.scenes,
                { load: template === "web" ? "peak" : "backlog", faults: [] },
              ],
            });
          }}
        >
          場面を足す
        </Button>
      </SpaceBetween>
    </ExpandableSection>
  );
}
