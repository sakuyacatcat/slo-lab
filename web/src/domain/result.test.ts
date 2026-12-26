import { fc, test } from "@fast-check/vitest";
import { describe, expect, it } from "vitest";
import { collect } from "./result";

describe("collect", () => {
  describe("すべて ok なら、値を元の順に並べた ok を返す", () => {
    it("境界値: 空の列 → ok([])", () => {
      expect(collect([])).toEqual({ kind: "ok", value: [] });
    });
    test.prop([fc.array(fc.integer())])(
      "性質: 任意の整数の列を 1 つずつ ok で包む → 元の列の ok",
      (values) => {
        const results = values.map((value) => ({ kind: "ok", value }) as const);
        expect(collect(results)).toEqual({ kind: "ok", value: values });
      },
    );
  });
  describe("err が 1 つでもあれば、誤りを元の順にすべて集めた err を返す", () => {
    it("境界値: err 1 つだけ → err([a])", () => {
      expect(collect([{ kind: "err", error: "a" }])).toEqual({
        kind: "err",
        error: ["a"],
      });
    });
    it("同値分割: err(a)、ok(1)、err(b) → err([a, b])", () => {
      expect(
        collect([
          { kind: "err", error: "a" },
          { kind: "ok", value: 1 },
          { kind: "err", error: "b" },
        ]),
      ).toEqual({ kind: "err", error: ["a", "b"] });
    });
  });
});
