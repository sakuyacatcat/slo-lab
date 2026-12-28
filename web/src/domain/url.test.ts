import { fc, test } from "@fast-check/vitest";
import { describe, expect, it } from "vitest";
import { batchInput, webSpec } from "./sample";
import {
  baseHashOf,
  baseTextIn,
  batchBaseHashOf,
  batchBaseTextIn,
  batchHashOf,
  batchTextIn,
  hashOf,
  specTextIn,
} from "./url";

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

describe("batchHashOf", () => {
  describe("batch の入力を、# から始まる batch= の値として書く", () => {
    it("同値分割: 見本の入力 → #batch= で始まり、記号を % で書いた 1 つの値", () => {
      const hash = batchHashOf(batchInput);
      expect(hash.startsWith("#batch=%7B%22records%22")).toBe(true);
      expect(hash).not.toMatch(/[{}"& ]/);
    });
    test.prop([
      fc.integer({ min: 1, max: 4_294_967_295 }),
      fc.option(fc.integer({ min: 1, max: 1_000_000 })),
    ])(
      "性質: 任意の records と checkpoint の間隔を書いた入力 → batchTextIn で、その入力の JSON に戻る",
      (records, checkpoint_interval) => {
        const input = { ...batchInput, records, checkpoint_interval };
        expect(batchTextIn(batchHashOf(input))).toBe(JSON.stringify(input));
      },
    );
  });
});

describe("batchTextIn", () => {
  describe("# の後ろの batch= の値だけを取り出す", () => {
    it("デシジョンテーブル: batch= がない、spec= だけがある、ほかの値のあとにある → undefined、undefined、その値", () => {
      expect([
        batchTextIn(""),
        batchTextIn(hashOf(webSpec)),
        batchTextIn("#a=1&batch=%7B%7D"),
      ]).toEqual([undefined, undefined, "{}"]);
    });
    it("同値分割: batch= だけがある URL → specTextIn は undefined", () => {
      expect(specTextIn(batchHashOf(batchInput))).toBeUndefined();
    });
  });
});

describe("baseHashOf", () => {
  describe("比べる相手を、構成の後ろに足す base= の値として書く", () => {
    it("同値分割: 見本の構成の後ろに、ピークを変えた基準を足す → 構成と基準を、別々に取り出せる", () => {
      const base = {
        ...webSpec,
        workload: { kind: "open" as const, normal: 200, peak: 450 },
      };
      const hash = `${hashOf(webSpec)}${baseHashOf(base)}`;
      expect(hash).toMatch(/^#spec=[^&]+&base=[^&]+$/);
      expect(specTextIn(hash)).toBe(JSON.stringify(webSpec));
      expect(baseTextIn(hash)).toBe(JSON.stringify(base));
    });
    it("デシジョンテーブル: 基準のない URL、batch の基準だけがある URL → undefined", () => {
      expect([
        baseTextIn(hashOf(webSpec)),
        baseTextIn(`${batchHashOf(batchInput)}${batchBaseHashOf(batchInput)}`),
      ]).toEqual([undefined, undefined]);
    });
  });
});

describe("batchBaseHashOf", () => {
  describe("比べる相手の batch の入力を、入力の後ろに足す basebatch= の値として書く", () => {
    it("同値分割: 見本の入力の後ろに、checkpoint を外した基準を足す → 入力と基準を、別々に取り出せる", () => {
      const base = { ...batchInput, checkpoint_interval: null };
      const hash = `${batchHashOf(batchInput)}${batchBaseHashOf(base)}`;
      expect(hash).toMatch(/^#batch=[^&]+&basebatch=[^&]+$/);
      expect(batchTextIn(hash)).toBe(JSON.stringify(batchInput));
      expect(batchBaseTextIn(hash)).toBe(JSON.stringify(base));
    });
    it("同値分割: Web の構成と基準の URL → batch の入力も、batch の基準もない", () => {
      const hash = `${hashOf(webSpec)}${baseHashOf(webSpec)}`;
      expect([batchTextIn(hash), batchBaseTextIn(hash)]).toEqual([
        undefined,
        undefined,
      ]);
    });
  });
});
