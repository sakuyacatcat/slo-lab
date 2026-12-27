import { describe, expect, expectTypeOf, it } from "vitest";
import init, { check as checkInWasm } from "../../wasm/slo_wasm.js";
import wasm from "../../wasm/slo_wasm_bg.wasm?url&inline";
import type { Result } from "../domain/result";
import type { CheckOutcomes } from "../generated/CheckOutcomes";
import type { ParseError } from "../generated/ParseError";
import type { Spec } from "../generated/Spec";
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

// Node には Web Worker がない。worker.ts を同じスレッドで動かし、client.ts の依頼を渡す。
Object.assign(globalThis, {
  self: globalThis,
  onmessage: null,
  reportError: (error: unknown) => {
    throw error;
  },
  Worker: class {
    postMessage(data: string, ports: MessagePort[]) {
      self.onmessage?.(new MessageEvent("message", { data, ports }));
    }
  },
});
await import("./worker");
const { check } = await import("./client");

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

  describe("状態が多すぎる構成を、成り立つと言わずに 10 万状態で打ち切る", () => {
    it("同値分割: 冪等あり、処理役 100 台 → どの性質も limitReached", async () => {
      const { stage } = retryWithoutIdempotency;
      const limitReached = {
        kind: "limitReached",
        bounds: { processor_crashes: 1, store_failures: 1 },
        states: 100_000,
      };
      expect(
        await check({
          ...retryWithoutIdempotency,
          stage: {
            ...stage,
            pool: { ...stage.pool, replicas: 100 },
            store: { ...stage.store, idempotent_effect: true },
          },
          faults: limitReached.bounds,
        }),
      ).toEqual({
        kind: "ok",
        value: {
          no_duplicate_effect: limitReached,
          no_lost_acked_work: limitReached,
          always_completable: limitReached,
        },
      });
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
