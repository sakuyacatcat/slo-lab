import FormField from "@cloudscape-design/components/form-field";
import Select from "@cloudscape-design/components/select";
import SpaceBetween from "@cloudscape-design/components/space-between";
import Toggle from "@cloudscape-design/components/toggle";
import { Diagram } from "./Diagram.jsx";

const ATTEMPTS = [
  { value: "1", label: "1 回 (retry なし)" },
  { value: "2", label: "2 回 (retry 1 回)" },
  { value: "3", label: "3 回 (retry 2 回)" },
];

/** 動かせる対策は 2 つだけ。残りの構成は、図で読むだけにする。 */
export function Inputs({ spec, countermeasures, onChange, direction = "vertical" }) {
  return (
    <SpaceBetween size="l" direction={direction}>
      <FormField label="送信回数の上限" description="初回を含む。client が timeout で再送する。">
        <Select
          selectedOption={ATTEMPTS.find(
            ({ value }) => value === String(countermeasures.maxAttempts),
          )}
          options={ATTEMPTS}
          onChange={({ detail }) =>
            onChange({ ...countermeasures, maxAttempts: Number(detail.selectedOption.value) })
          }
        />
      </FormField>
      <FormField
        label="DB への書き込み"
        description="同じ request を 2 回書いても、効果は 1 回になる。"
      >
        <Toggle
          checked={countermeasures.idempotent}
          onChange={({ detail }) => onChange({ ...countermeasures, idempotent: detail.checked })}
        >
          冪等にする
        </Toggle>
      </FormField>
      <FormField label="構成の概要">
        <div style={{ maxWidth: 400 }}>
          <Diagram spec={spec} countermeasures={countermeasures} />
        </div>
      </FormField>
    </SpaceBetween>
  );
}
