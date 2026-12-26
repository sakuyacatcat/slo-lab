import { describe, expect, expectTypeOf, it } from "vitest";
import init, { echo } from "../../wasm/slo_wasm.js";
import wasm from "../../wasm/slo_wasm_bg.wasm?url&inline";
import type { Result } from "../domain/result";
import type { Echo } from "../generated/Echo";
import type { EchoCount } from "../generated/EchoCount";
import type { EchoError } from "../generated/EchoError";
import { parseEchoResponse } from "./parse";

const files = import.meta.glob<string>("../../../fixtures/echo/*/*.json", {
  eager: true,
  import: "default",
  query: "?raw",
});
const inputs = Object.keys(files).filter((path) =>
  path.endsWith("/input.json"),
);

await init({ module_or_path: fetch(wasm) });

describe("echo", () => {
  describe("実物の Wasm が、ネイティブの Rust と同じバイト列を返す", () => {
    it.each(inputs)(
      "デシジョンテーブル: %s → 同じ場所の output.json",
      (path) => {
        const output = files[path.replace("input.json", "output.json")];
        expect(`${echo(files[path] ?? "")}\n`).toBe(output);
      },
    );
  });
});

describe("parseEchoResponse", () => {
  describe("domain の Result に代入できる型を返す", () => {
    it("同値分割: 任意の応答 → Result<Echo, EchoError>", () => {
      expectTypeOf(parseEchoResponse).returns.toExtend<
        Result<Echo, EchoError>
      >();
    });
  });
});

describe("EchoCount", () => {
  describe("素の number と取り違えられない", () => {
    it("同値分割: number → 代入できない", () => {
      expectTypeOf<number>().not.toExtend<EchoCount>();
    });
  });
});
