import { describe, expect, expectTypeOf, it } from "vitest";
import init, { simulate as simulateInWasm } from "../../wasm/slo_wasm.js";
import wasm from "../../wasm/slo_wasm_bg.wasm?url&inline";
import type { Result } from "../domain/result";
import type { ParseError } from "../generated/ParseError";
import type { Simulated } from "../generated/Simulated";
import type { Spec } from "../generated/Spec";
import { clientOnThisThread } from "./client-on-this-thread";
import { parseSimulateResponse } from "./parse";

const files = import.meta.glob<string>("../../../fixtures/sim/*/*.json", {
  eager: true,
  import: "default",
  query: "?raw",
});
const inputs = Object.keys(files).filter((path) =>
  path.endsWith("/input.json"),
);

await init({ module_or_path: fetch(wasm) });
const { simulate } = await clientOnThisThread();

/** 毎秒 200 件が届く Web。1 台しかない Store が 60 秒に失われる。 */
const singleStoreFailure: Spec = {
  stage: {
    delivery: {
      max_attempts: 2,
      redelivery: { kind: "clientRetry", timeout: 1 },
      ack: { kind: "afterEffect", effect_at: 0.8 },
    },
    pool: {
      replicas: 3,
      concurrency: 3,
      service: { kind: "exponential", mean: 0.02 },
    },
    store: { nodes: { kind: "single" }, idempotent_effect: true },
  },
  workload: { kind: "open", normal: 200, peak: 450 },
  slos: [],
  faults: { processor_crashes: 0, store_failures: 1 },
  scenarios: [
    {
      load: "normal",
      faults: [{ fault: "storeFailure", at: { kind: "at", time: 60 } }],
    },
  ],
};

describe("simulate", () => {
  describe("実物の Wasm が、ネイティブの Rust と同じバイト列を返す", () => {
    it.each(inputs)(
      "デシジョンテーブル: %s → 同じ場所の output.json",
      (path) => {
        const output = files[path.replace("input.json", "output.json")];
        expect(`${simulateInWasm(files[path] ?? "")}\n`).toBe(output);
      },
    );

    // 対数の値が最後の桁だけ違うと、ほかの fixture の応答は変わらず、これだけが変わる。
    it("同値分割: 1 件の batch を seed 0 から 99 → 処理時間の最後の桁まで outputs.json と一致", () => {
      const directory = "../../../fixtures/sim/one-item-batch";
      const spec = files[`${directory}/spec.json`] ?? "";
      const outputs = Array.from({ length: 100 }, (_, seed) =>
        simulateInWasm(`{"spec":${spec},"seed":${String(seed)}}`),
      );
      expect(`[${outputs.join(",\n")}]\n`).toBe(
        files[`${directory}/outputs.json`],
      );
    });
  });

  describe("実物の Wasm の結果は、Spec と seed だけで決まる", () => {
    it("同値分割: seed が 1、1、2 → 1 どうしは同じバイト列で、2 は違うバイト列", () => {
      const spec: Spec = {
        ...singleStoreFailure,
        workload: { kind: "open", normal: 2, peak: 2 },
      };
      const [first, second, other] = [1, 1, 2].map((seed) =>
        simulateInWasm(JSON.stringify({ spec, seed })),
      );
      expect(second).toBe(first);
      expect(other).not.toBe(first);
    });
  });

  describe("client.ts から worker.ts を通して、実物の Wasm の結果を受け取る", () => {
    // 障害の前の 60 秒に届く件数は、平均 12,000 のポアソン分布に従う。許容幅は標準偏差の 5 倍。
    // 障害の瞬間に処理中で成功しない Item は平均 4 件以下で、この幅に比べて小さい。
    it("同値分割: 1 台の Store が 60 秒に失われる → 上限の 600 秒まで走り、回復せず、成功は障害の前に届いた件数", async () => {
      const response = await simulate({ spec: singleStoreFailure, seed: 1 });
      const result = response.kind === "ok" ? response.value[0] : undefined;
      expect(result).toMatchObject({
        kind: "open",
        observed_seconds: 600,
        incident: { recovery: { kind: "doesNotRecover" } },
      });
      const succeeded = result?.counts.succeeded ?? 0;
      expect(Math.abs(succeeded - 12_000)).toBeLessThan(5 * Math.sqrt(12_000));
    });
  });
});

describe("parseSimulateResponse", () => {
  describe("domain の Result に代入できる型を返す", () => {
    it("同値分割: 任意の応答 → Result<Simulated[], ParseError>", () => {
      expectTypeOf(parseSimulateResponse).returns.toExtend<
        Result<Simulated[], ParseError>
      >();
    });
  });
});
