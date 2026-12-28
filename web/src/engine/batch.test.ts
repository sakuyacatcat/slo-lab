import { describe, expect, expectTypeOf, it } from "vitest";
import init, {
  batchSpec as batchSpecInWasm,
  defaultBatchSpec as defaultBatchSpecInWasm,
} from "../../wasm/slo_wasm.js";
import wasm from "../../wasm/slo_wasm_bg.wasm?url&inline";
import type { Result } from "../domain/result";
import { batchInput, batchSpec as sampleSpec } from "../domain/sample";
import type { Batch } from "../generated/Batch";
import type { ParseError } from "../generated/ParseError";
import { clientOnThisThread } from "./client-on-this-thread";
import { parseBatchResponse } from "./parse";

const files = import.meta.glob<string>("../../../fixtures/batch/*/*.json", {
  eager: true,
  import: "default",
  query: "?raw",
});
const inputs = Object.keys(files).filter((path) =>
  path.endsWith("/input.json"),
);

await init({ module_or_path: fetch(wasm) });
const { batchSpec, defaultBatchSpec } = await clientOnThisThread();

describe("batchSpec", () => {
  describe("実物の Wasm が、ネイティブの Rust と同じバイト列を返す", () => {
    it.each(inputs)(
      "デシジョンテーブル: %s → 同じ場所の output.json",
      (path) => {
        const output = files[path.replace("input.json", "output.json")];
        expect(`${batchSpecInWasm(files[path] ?? "")}\n`).toBe(output);
      },
    );
    it("同値分割: fixtures/batch の入力の数 → 8 つ", () => {
      expect(inputs).toHaveLength(8);
    });
  });
  describe("client.ts から worker.ts を通して、読んだ入力と作った構成を返す", () => {
    it("同値分割: 見本の入力の JSON → 同じ入力と、Item が 1,000 個の構成", async () => {
      const response = await batchSpec(JSON.stringify(batchInput));
      expect(response).toEqual({
        kind: "ok",
        value: { input: batchInput, spec: sampleSpec },
      });
    });
    it("同値分割: JSON でない文字列 → invalidJson", async () => {
      expect(await batchSpec("{")).toEqual({
        kind: "err",
        error: { kind: "invalidJson" },
      });
    });
  });
});

describe("parseBatchResponse", () => {
  describe("domain の Result に代入できる型を返す", () => {
    it("同値分割: 任意の応答 → Result<Batch, ParseError>", () => {
      expectTypeOf(parseBatchResponse).returns.toExtend<
        Result<Batch, ParseError>
      >();
    });
  });
});

describe("defaultBatchSpec", () => {
  describe("画面で batch を選んだ直後に出す入力と、その構成を返す", () => {
    it("同値分割: 実物の Wasm を引数なしで呼ぶ → fixtures/batch/default の output.json", () => {
      expect(`${defaultBatchSpecInWasm()}\n`).toBe(
        files["../../../fixtures/batch/default/output.json"],
      );
    });
    it("同値分割: client.ts から worker.ts を通して呼ぶ → 見本の入力と構成の ok", async () => {
      expect(await defaultBatchSpec()).toEqual({
        kind: "ok",
        value: { input: batchInput, spec: sampleSpec },
      });
    });
  });
});
