import { describe, expect, expectTypeOf, it } from "vitest";
import init, { check as checkInWasm } from "../../wasm/slo_wasm.js";
import wasm from "../../wasm/slo_wasm_bg.wasm?url&inline";
import type { Result } from "../domain/result";
import type { CheckOutcomes } from "../generated/CheckOutcomes";
import type { ParseError } from "../generated/ParseError";
import type { Spec } from "../generated/Spec";
import { clientOnThisThread } from "./client-on-this-thread";
import { parseCheckResponse } from "./parse";

const files = import.meta.glob<string>("../../../fixtures/check/*/*.json", {
  eager: true,
  import: "default",
  query: "?raw",
});
const inputs = Object.keys(files).filter((path) =>
  path.endsWith("/input.json"),
);

await init({ module_or_path: fetch(wasm) });
const { check } = await clientOnThisThread();

/** 処理役 2 台、crash 1 回まで、retry あり、冪等なし。 */
const retryWithoutIdempotency: Spec = {
  stage: {
    delivery: {
      max_attempts: 2,
      redelivery: { kind: "clientRetry", timeout: 1 },
      ack: { kind: "afterEffect", effect_at: 0.8 },
    },
    pool: {
      replicas: 2,
      concurrency: 4,
      service: { kind: "exponential", mean: 0.02 },
    },
    store: {
      nodes: { kind: "standby", replication: { kind: "sync" }, failover: 30 },
      idempotent_effect: false,
    },
  },
  workload: { kind: "open", normal: 200, peak: 450 },
  slos: [],
  faults: { processor_crashes: 1, store_failures: 0 },
  scenarios: [],
};

describe("check", () => {
  describe("実物の Wasm が、ネイティブの Rust と同じバイト列を返す", () => {
    it.each(inputs)(
      "デシジョンテーブル: %s → 同じ場所の output.json",
      (path) => {
        const output = files[path.replace("input.json", "output.json")];
        expect(`${checkInWasm(files[path] ?? "")}\n`).toBe(output);
      },
    );
  });

  describe("client.ts から worker.ts を通して、実物の Wasm の反例を受け取る", () => {
    it("同値分割: retry あり、冪等なし → NoDuplicateEffect の反例が 6 手", async () => {
      const response = await check(retryWithoutIdempotency);
      const trace =
        response.kind === "ok" &&
        response.value.no_duplicate_effect.kind === "violated"
          ? response.value.no_duplicate_effect.trace
          : [];
      expect(trace.map(({ kind }) => kind)).toEqual([
        "dispatch",
        "dispatch",
        "start",
        "effect",
        "start",
        "effect",
      ]);
    });
  });

  describe("処理役が多い構成も、最後まで調べる。処理役の番号だけが違う状態は 1 つと数える", () => {
    it("デシジョンテーブル: 冪等あり、処理役 4 台、100 台、100 万台 → どれも同じ状態の数で holds", async () => {
      const { stage } = retryWithoutIdempotency;
      const bounds = { processor_crashes: 1, store_failures: 1 };
      const checked = (replicas: number) =>
        check({
          ...retryWithoutIdempotency,
          stage: {
            ...stage,
            pool: { ...stage.pool, replicas },
            store: { ...stage.store, idempotent_effect: true },
          },
          faults: bounds,
        });
      const four = await checked(4);
      expect(four).toEqual({
        kind: "ok",
        value: {
          no_duplicate_effect: { kind: "holds", bounds, states: 222 },
          no_lost_acked_work: { kind: "holds", bounds, states: 222 },
          always_completable: { kind: "holds", bounds, states: 54 },
        },
      });
      expect(await checked(100)).toEqual(four);
      expect(await checked(1_000_000)).toEqual(four);
    });
  });
});

describe("parseCheckResponse", () => {
  describe("domain の Result に代入できる型を返す", () => {
    it("同値分割: 任意の応答 → Result<CheckOutcomes, ParseError>", () => {
      expectTypeOf(parseCheckResponse).returns.toExtend<
        Result<CheckOutcomes, ParseError>
      >();
    });
  });
});
