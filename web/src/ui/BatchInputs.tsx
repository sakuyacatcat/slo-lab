import ColumnLayout from "@cloudscape-design/components/column-layout";
import FormField from "@cloudscape-design/components/form-field";
import Input from "@cloudscape-design/components/input";
import Select from "@cloudscape-design/components/select";
import Toggle from "@cloudscape-design/components/toggle";
import {
  type BatchDraft,
  type BatchField,
  type BatchTextField,
  batchFieldsInUse,
} from "../domain/batchForm";
import { fieldHint, toggleHint } from "../domain/compare";
import { count } from "../domain/number";

const LABELS: Readonly<Record<BatchTextField, string>> = {
  records: "records の総数",
  workers: "Worker の台数",
  recordsPerSecond: "Worker 1 台の速さ (records/秒)",
  checkpointInterval: "checkpoint の間隔 (records)",
  start: "開始の時刻 (時:分)",
  deadline: "期限の時刻 (時:分)",
  visibilityTimeout: "再配信までの時間 (秒)",
};

const CLOCKS: readonly BatchTextField[] = ["start", "deadline"];

/** 初回を含む受信回数。Queue が、返事のない Item を配り直す。 */
const ATTEMPTS = Array.from({ length: 10 }, (_, index) => {
  const attempts = index + 1;
  return {
    value: count(attempts),
    label: attempts === 1 ? "1 回 (再配信なし)" : `${count(attempts)} 回`,
  };
});

/** 入力欄の誤り。欄ごとに、下に出す文。 */
export type BatchFieldErrors = Readonly<Partial<Record<BatchField, string>>>;

/** batch テンプレートの入力欄。書きかけの文字列を、そのまま親に返す。 */
export function BatchInputs({
  draft,
  errors,
  baseline,
  onChange,
}: {
  readonly draft: BatchDraft;
  readonly errors: BatchFieldErrors;
  /** 比べる相手の入力欄。違う欄の下に、基準の値を出す。 */
  readonly baseline?: BatchDraft | undefined;
  readonly onChange: (draft: BatchDraft) => void;
}) {
  const used = batchFieldsInUse(draft);
  const usedBefore = baseline === undefined ? [] : batchFieldsInUse(baseline);
  /** 基準の欄の中身。基準がなければ、いまと同じとみなす。 */
  const before = (field: BatchTextField) =>
    baseline === undefined
      ? draft[field]
      : usedBefore.includes(field)
        ? baseline[field]
        : undefined;
  const toggled = (
    field:
      | "checkpoint"
      | "idempotent"
      | "ownTimeout"
      | "ackAfterWrite"
      | "serviceVaries",
  ) => baseline !== undefined && toggleHint(baseline[field], draft[field]);
  const text = (field: BatchTextField) =>
    used.includes(field) && (
      <FormField
        label={LABELS[field]}
        errorText={errors[field]}
        constraintText={fieldHint(before(field), draft[field])}
      >
        <Input
          type={CLOCKS.includes(field) ? "text" : "number"}
          inputMode={CLOCKS.includes(field) ? "text" : "decimal"}
          value={draft[field]}
          onChange={({ detail }) => {
            onChange({ ...draft, [field]: detail.value });
          }}
        />
      </FormField>
    );
  return (
    <ColumnLayout columns={2} minColumnWidth={130}>
      {text("records")}
      {text("workers")}
      {text("recordsPerSecond")}
      <FormField
        label="処理時間のばらつき"
        constraintText={toggled("serviceVaries")}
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
      <FormField
        label="障害のあとの再開"
        constraintText={toggled("checkpoint")}
      >
        <Toggle
          checked={draft.checkpoint}
          onChange={({ detail }) => {
            onChange({ ...draft, checkpoint: detail.checked });
          }}
        >
          checkpoint から再開する
        </Toggle>
      </FormField>
      {text("checkpointInterval")}
      {text("start")}
      {text("deadline")}
      <FormField
        label="受信回数の上限"
        errorText={errors.maxAttempts}
        constraintText={
          baseline !== undefined &&
          baseline.maxAttempts !== draft.maxAttempts &&
          `基準は ${count(baseline.maxAttempts)} 回`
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
        label="Storage への書き込み"
        constraintText={toggled("idempotent")}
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
      <FormField label="ack の順番" constraintText={toggled("ackAfterWrite")}>
        <Toggle
          checked={draft.ackAfterWrite}
          onChange={({ detail }) => {
            onChange({ ...draft, ackAfterWrite: detail.checked });
          }}
        >
          書き込んでから ack を返す
        </Toggle>
      </FormField>
      <FormField
        label="再配信までの時間"
        constraintText={toggled("ownTimeout")}
      >
        <Toggle
          checked={draft.ownTimeout}
          onChange={({ detail }) => {
            onChange({ ...draft, ownTimeout: detail.checked });
          }}
        >
          自分で決める
        </Toggle>
      </FormField>
      {text("visibilityTimeout")}
    </ColumnLayout>
  );
}
