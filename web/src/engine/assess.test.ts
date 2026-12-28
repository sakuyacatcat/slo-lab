import { describe, expect, expectTypeOf, it } from "vitest";
import init, { assess as assessInWasm } from "../../wasm/slo_wasm.js";
import wasm from "../../wasm/slo_wasm_bg.wasm?url&inline";
import type { Result } from "../domain/result";
import type { Finding } from "../generated/Finding";
import type { ParseError } from "../generated/ParseError";
import type { Spec } from "../generated/Spec";
import { clientOnThisThread } from "./client-on-this-thread";
import { parseAssessResponse } from "./parse";

const files = import.meta.glob<string>("../../../fixtures/assess/*/*.json", {
  eager: true,
  import: "default",
  query: "?raw",
});
const inputs = Object.keys(files).filter((path) =>
  path.endsWith("/input.json"),
);

await init({ module_or_path: fetch(wasm) });
const { assess } = await clientOnThisThread();

/** 処理役 2 台、crash 1 回まで、retry あり、冪等なし。1 台が止まっても、毎秒 200 件より少なければ処理できる。SLO と場面はない。 */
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
  workload: { kind: "open", normal: 100, peak: 150 },
  slos: [],
  faults: { processor_crashes: 1, store_failures: 0 },
  scenarios: [],
};

describe("assess", () => {
  describe("実物の Wasm が、ネイティブの Rust と同じバイト列を返す", () => {
    it.each(inputs)(
      "デシジョンテーブル: %s → 同じ場所の output.json",
      (path) => {
        const output = files[path.replace("input.json", "output.json")];
        expect(`${assessInWasm(files[path] ?? "")}\n`).toBe(output);
      },
    );
  });

  describe("client.ts から worker.ts を通して、実物の Wasm の所見を受け取る", () => {
    // 1 台が止まると、残りの 1 台が 4 件ずつ、1 件を 20 ミリ秒で処理する。毎秒 200 件で、ピークの 150 件より多い。
    it("同値分割: retry あり、冪等なし → 二重書き込み禁止だけが notMet で、根拠は 6 手の反例", async () => {
      const response = await assess({ spec: retryWithoutIdempotency, seed: 1 });
      const findings = response.kind === "ok" ? response.value : [];
      expect(
        findings.map(({ requirement, verdict }) => [requirement.kind, verdict]),
      ).toEqual([
        ["noDuplicateEffect", "notMet"],
        ["noLostAckedWork", "met"],
        ["alwaysCompletable", "met"],
        ["capacity", "met"],
      ]);
      const [evidence] = findings[0]?.evidence ?? [];
      const trace =
        evidence?.kind === "checked" && evidence.outcome.kind === "violated"
          ? evidence.outcome.trace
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
});

describe("parseAssessResponse", () => {
  describe("domain の Result に代入できる型を返す", () => {
    it("同値分割: 任意の応答 → Result<Finding[], ParseError>", () => {
      expectTypeOf(parseAssessResponse).returns.toExtend<
        Result<Finding[], ParseError>
      >();
    });
  });
});
