import { describe, expect, expectTypeOf, it } from "vitest";
import init, { parseSpec } from "../../wasm/slo_wasm.js";
import wasm from "../../wasm/slo_wasm_bg.wasm?url&inline";
import type { Result } from "../domain/result";
import type { ParseError } from "../generated/ParseError";
import type { Spec } from "../generated/Spec";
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
