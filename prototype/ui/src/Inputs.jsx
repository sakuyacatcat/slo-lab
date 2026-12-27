import FormField from "@cloudscape-design/components/form-field";
import KeyValuePairs from "@cloudscape-design/components/key-value-pairs";
import Select from "@cloudscape-design/components/select";
import SpaceBetween from "@cloudscape-design/components/space-between";
import Toggle from "@cloudscape-design/components/toggle";

const ATTEMPTS = [
  { value: "1", label: "1 回 (retry なし)" },
  { value: "2", label: "2 回 (retry 1 回)" },
  { value: "3", label: "3 回 (retry 2 回)" },
];

/** 動かせる対策は 2 つだけ。残りの構成は読むだけにする。 */
export function Inputs({ spec, countermeasures, onChange, direction = "vertical" }) {
  const { pool, delivery, store } = spec.stage;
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
      <KeyValuePairs
        columns={direction === "vertical" ? 1 : 3}
        items={[
          {
            label: "負荷",
            value: `通常 ${spec.workload.normal} 件/秒、ピーク ${spec.workload.peak} 件/秒`,
          },
          {
            label: "App",
            value: `${pool.replicas} 台 × 同時 ${pool.concurrency} 件、処理 ${pool.service.mean * 1000} ms`,
          },
          {
            label: "DB",
            value: `同期複製、failover ${store.nodes.failover} 秒、client timeout ${delivery.redelivery.timeout} 秒`,
          },
        ]}
      />
    </SpaceBetween>
  );
}
