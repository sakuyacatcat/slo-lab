import { fc, test } from "@fast-check/vitest";
import { describe, expect, it } from "vitest";
import { webSpec } from "./sample";
import { hashOf, specTextIn } from "./url";

describe("hashOf", () => {
  describe("Spec を、# から始まる spec= の値として書く", () => {
    it("同値分割: 見本の Spec → #spec= で始まり、記号を % で書いた 1 つの値", () => {
      const hash = hashOf(webSpec);
      expect(hash.startsWith("#spec=%7B%22stage%22")).toBe(true);
      expect(hash).not.toMatch(/[{}"& ]/);
    });
    test.prop([
      fc.double({ min: 0, max: 10_000, noNaN: true }),
      fc.double({ min: 0, max: 1, noNaN: true }),
    ])(
      "性質: 任意の到着率と目標を書いた Spec → specTextIn で、その Spec の JSON に戻る",
      (peak, objective) => {
        const spec = {
          ...webSpec,
          workload: { kind: "open" as const, normal: 1, peak },
          slos: [{ kind: "availability" as const, objective, window: 60 }],
        };
        expect(specTextIn(hashOf(spec))).toBe(JSON.stringify(spec));
      },
    );
  });
});

describe("specTextIn", () => {
  describe("# の後ろの spec= の値を、元の文字列に戻す", () => {
    it("同値分割: ほかの値に挟まれた spec= → その値だけ", () => {
      expect(specTextIn("#a=1&spec=%7B%22x%22%3A1%7D&b=2")).toBe('{"x":1}');
    });
    it("境界値: 空の文字列と、spec= のない # → undefined", () => {
      expect([specTextIn(""), specTextIn("#seed=1")]).toEqual([
        undefined,
        undefined,
      ]);
    });
    it("境界値: 値が空の spec= → 空の文字列", () => {
      expect(specTextIn("#spec=")).toBe("");
    });
    it("同値分割: % の後ろが 16 進数でない値 → 書かれたままの文字列", () => {
      expect(specTextIn("#spec=%zz")).toBe("%zz");
    });
  });
});
