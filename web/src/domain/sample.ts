import type { BatchInput } from "../generated/BatchInput";
import type { Spec } from "../generated/Spec";

/** テストで使う見本。画面を開いた直後に出す Web の構成と同じ値 (ADR-0031)。 */
export const webSpec: Spec = {
  stage: {
    delivery: {
      max_attempts: 2,
      redelivery: { kind: "clientRetry", timeout: 1 },
      ack: { kind: "afterEffect", effect_at: 0.8 },
    },
    pool: {
      replicas: 5,
      concurrency: 3,
      service: { kind: "exponential", mean: 0.02 },
    },
    store: {
      nodes: { kind: "standby", replication: { kind: "sync" }, failover: 30 },
      idempotent_effect: true,
    },
  },
  workload: { kind: "open", normal: 200, peak: 300 },
  slos: [
    { kind: "availability", objective: 0.9995, window: 2_592_000 },
    { kind: "latency", threshold: 0.3, objective: 0.99 },
  ],
  faults: { processor_crashes: 1, store_failures: 1 },
  scenarios: [
    { load: "normal", faults: [] },
    {
      load: "peak",
      faults: [{ fault: "storeFailure", at: { kind: "at", time: 60 } }],
    },
  ],
};

/** テストで使う見本。`batchInput` から batch テンプレートが作る構成と同じ形。 */
export const batchSpec: Spec = {
  stage: {
    delivery: {
      max_attempts: 5,
      redelivery: { kind: "visibility", timeout: 120 },
      ack: { kind: "afterEffect", effect_at: 0 },
    },
    pool: {
      replicas: 3,
      concurrency: 1,
      // 1 台の担当分の 333,333.3 件を 333 個の Item に分け、毎秒 30 件で処理する。
      service: { kind: "fixed", time: 33.3667000333667 },
    },
    store: {
      nodes: { kind: "standby", replication: { kind: "sync" }, failover: 0 },
      idempotent_effect: true,
    },
  },
  workload: { kind: "backlog", items: 999, start: 1800 },
  slos: [{ kind: "completion", deadline: 21_600 }],
  faults: { processor_crashes: 1, store_failures: 0 },
  scenarios: [
    { load: "backlog", faults: [] },
    {
      load: "backlog",
      faults: [{ fault: "processorCrash", at: { kind: "sweep", points: 8 } }],
    },
  ],
};

/** テストで使う見本。画面で batch を選んだ直後に出す入力と同じ値。 */
export const batchInput: BatchInput = {
  records: 1_000_000,
  workers: 3,
  records_per_second: 30,
  checkpoint_interval: 1000,
  start: 1800,
  deadline: 21_600,
  visibility_timeout: null,
  max_attempts: 5,
  idempotent_write: true,
  ack_before_write: false,
  varying_service: false,
  scenarios: batchSpec.scenarios,
  faults: batchSpec.faults,
};
