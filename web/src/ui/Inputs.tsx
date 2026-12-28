import ColumnLayout from "@cloudscape-design/components/column-layout";
import FormField from "@cloudscape-design/components/form-field";
import Input from "@cloudscape-design/components/input";
import Select from "@cloudscape-design/components/select";
import Toggle from "@cloudscape-design/components/toggle";
import { fieldHint, toggleHint } from "../domain/compare";
import { count } from "../domain/number";
import {
  type Db,
  type Field,
  type NumberField,
  type WebDraft,
  fieldsInUse,
} from "../domain/webForm";

const LABELS: Readonly<Record<NumberField, string>> = {
  normal: "通常の到着率 (件/秒)",
  peak: "ピークの到着率 (件/秒)",
  replicas: "App の台数",
  concurrency: "App 1 台の同時処理数",
  processingMs: "平均の処理時間 (ms)",
  timeoutSeconds: "client の timeout (秒)",
  failoverSeconds: "failover にかかる時間 (秒)",
  lagSeconds: "複製の遅れ (秒)",
  availabilityPercent: "Availability の目標 (%)",
  windowDays: "Availability の期間 (日)",
  latencyMs: "Latency の閾値 (ms)",
  latencyPercent: "Latency の目標 (%)",
};

/** 初回を含む送信回数。client が timeout で再送する。 */
const ATTEMPTS = Array.from({ length: 10 }, (_, index) => {
  const attempts = index + 1;
  return {
    value: count(attempts),
    label: attempts === 1 ? "1 回 (再送なし)" : `${count(attempts)} 回`,
  };
});

const DBS: readonly { readonly value: Db; readonly label: string }[] = [
  { value: "single", label: "1 台だけ" },
  { value: "sync", label: "2 台、同期複製" },
  { value: "async", label: "2 台、非同期複製" },
];

/** 入力欄の誤り。欄ごとに、下に出す文。 */
export type FieldErrors = Readonly<Partial<Record<Field, string>>>;

/** Web テンプレートの入力欄。書きかけの文字列を、そのまま親に返す。 */
export function Inputs({
  draft,
  errors,
  baseline,
  onChange,
}: {
  readonly draft: WebDraft;
  readonly errors: FieldErrors;
  /** 比べる相手の入力欄。違う欄の下に、基準の値を出す。 */
  readonly baseline?: WebDraft | undefined;
  readonly onChange: (draft: WebDraft) => void;
}) {
  const used = fieldsInUse(draft.db);
  const usedBefore = baseline === undefined ? [] : fieldsInUse(baseline.db);
  /** 基準の欄の中身。基準がなければ、いまと同じとみなす。 */
  const before = (field: NumberField) =>
    baseline === undefined
      ? draft[field]
      : usedBefore.includes(field)
        ? baseline[field]
        : undefined;
  const label = (options: typeof ATTEMPTS | typeof DBS, value: string) =>
    options.find((option) => option.value === value)?.label ?? value;
  const number = (field: NumberField) =>
    used.includes(field) && (
      <FormField
        label={LABELS[field]}
        errorText={errors[field]}
        constraintText={fieldHint(before(field), draft[field])}
      >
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
    <ColumnLayout columns={2} minColumnWidth={130}>
      {number("normal")}
      {number("peak")}
      {number("replicas")}
      {number("concurrency")}
      {number("processingMs")}
      <FormField
        label="処理時間のばらつき"
        constraintText={
          baseline !== undefined &&
          toggleHint(baseline.serviceVaries, draft.serviceVaries)
        }
      >
        <Toggle
          checked={draft.serviceVaries}
          onChange={({ detail }) => {
            onChange({ ...draft, serviceVaries: detail.checked });
          }}
        >
          ばらつく (指数分布)
        </Toggle>
      </FormField>
      {number("timeoutSeconds")}
      <FormField
        label="送信回数の上限"
        errorText={errors.maxAttempts}
        constraintText={
          baseline !== undefined &&
          baseline.maxAttempts !== draft.maxAttempts &&
          `基準は ${label(ATTEMPTS, count(baseline.maxAttempts))}`
        }
      >
        <Select
          selectedOption={
            ATTEMPTS.find(({ value }) => value === count(draft.maxAttempts)) ??
            null
          }
          options={ATTEMPTS}
          onChange={({ detail }) => {
            onChange({
              ...draft,
              maxAttempts: Number(detail.selectedOption.value),
            });
          }}
        />
      </FormField>
      <FormField
        label="DB への書き込み"
        constraintText={
          baseline !== undefined &&
          toggleHint(baseline.idempotent, draft.idempotent)
        }
      >
        <Toggle
          checked={draft.idempotent}
          onChange={({ detail }) => {
            onChange({ ...draft, idempotent: detail.checked });
          }}
        >
          冪等にする
        </Toggle>
      </FormField>
      <FormField
        label="response の順番"
        constraintText={
          baseline !== undefined &&
          toggleHint(baseline.ackAfterWrite, draft.ackAfterWrite)
        }
      >
        <Toggle
          checked={draft.ackAfterWrite}
          onChange={({ detail }) => {
            onChange({ ...draft, ackAfterWrite: detail.checked });
          }}
        >
          書き込んでから返す
        </Toggle>
      </FormField>
      <FormField
        label="DB の組み方"
        constraintText={
          baseline !== undefined &&
          baseline.db !== draft.db &&
          `基準は ${label(DBS, baseline.db)}`
        }
      >
        <Select
          selectedOption={DBS.find(({ value }) => value === draft.db) ?? null}
          options={DBS}
          onChange={({ detail }) => {
            const db = DBS.find(
              ({ value }) => value === detail.selectedOption.value,
            );
            onChange({ ...draft, db: db?.value ?? draft.db });
          }}
        />
      </FormField>
      {number("failoverSeconds")}
      {number("lagSeconds")}
      {number("availabilityPercent")}
      {number("windowDays")}
      {number("latencyMs")}
      {number("latencyPercent")}
    </ColumnLayout>
  );
}
