import { describe, expect, expectTypeOf, it } from "vitest";
import init, {
  defaultWebSpec as defaultWebSpecInWasm,
  parseSpec,
} from "../../wasm/slo_wasm.js";
import wasm from "../../wasm/slo_wasm_bg.wasm?url&inline";
import type { Result } from "../domain/result";
import type { ParseError } from "../generated/ParseError";
import type { Spec } from "../generated/Spec";
import { clientOnThisThread } from "./client-on-this-thread";
import { parseSpecResponse } from "./parse";

const files = import.meta.glob<string>("../../../fixtures/spec/*/*.json", {
  eager: true,
  import: "default",
  query: "?raw",
});
const inputs = Object.keys(files).filter((path) =>
  path.endsWith("/input.json"),
);

await init({ module_or_path: fetch(wasm) });
const { defaultWebSpec } = await clientOnThisThread();

describe("parseSpec", () => {
  describe("実物の Wasm が、ネイティブの Rust と同じバイト列を返す", () => {
    it.each(inputs)(
      "デシジョンテーブル: %s → 同じ場所の output.json",
      (path) => {
        const output = files[path.replace("input.json", "output.json")];
        expect(`${parseSpec(files[path] ?? "")}\n`).toBe(output);
      },
    );
  });
});

describe("parseSpecResponse", () => {
  describe("domain の Result に代入できる型を返す", () => {
    it("同値分割: 任意の応答 → Result<Spec, ParseError>", () => {
      expectTypeOf(parseSpecResponse).returns.toExtend<
        Result<Spec, ParseError>
      >();
    });
  });
});

describe("defaultWebSpec", () => {
  describe("画面を開いた直後に出す Web の構成を、parseSpec の応答の形で返す", () => {
    it("同値分割: 実物の Wasm を引数なしで呼ぶ → fixtures/spec/default-web の output.json", () => {
      expect(`${defaultWebSpecInWasm()}\n`).toBe(
        files["../../../fixtures/spec/default-web/output.json"],
      );
    });
    it("同値分割: client.ts から worker.ts を通して呼ぶ → App 5 台、ピーク 300 件/秒の ok", async () => {
      const response = await defaultWebSpec();
      const spec = response.kind === "ok" ? response.value : undefined;
      expect(spec?.stage.pool.replicas).toBe(5);
      expect(spec?.workload).toEqual({ kind: "open", normal: 200, peak: 300 });
    });
  });
});
