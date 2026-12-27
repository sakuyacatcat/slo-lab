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
