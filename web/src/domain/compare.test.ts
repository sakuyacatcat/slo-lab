import { describe, expect, it } from "vitest";
import { fieldHint, toggleHint } from "./compare";

describe("fieldHint", () => {
  describe("基準と中身が違う欄にだけ、基準の中身を出す", () => {
    it("デシジョンテーブル: 同じ文字、違う数、違う時刻 → なし、基準の数、基準の時刻", () => {
      expect([
        fieldHint("5", "5"),
        fieldHint("3", "5"),
        fieldHint("06:00", "03:00"),
      ]).toEqual([undefined, "基準は 3", "基準は 06:00"]);
    });
    it("同値分割: 書き方だけが違う同じ数 (5 と 5.0、0.5 と .5、前後の空白) → なし", () => {
      expect([
        fieldHint("5", "5.0"),
        fieldHint("0.5", ".5"),
        fieldHint(" 5", "5 "),
      ]).toEqual([undefined, undefined, undefined]);
    });
    it("デシジョンテーブル: いまの欄が空、数でない文字、基準と同じ数でない文字 → どれも基準の中身を出す", () => {
      expect([
        fieldHint("5", ""),
        fieldHint("5", "五"),
        fieldHint("0", ""),
      ]).toEqual(["基準は 5", "基準は 5", "基準は 0"]);
    });
    it("同値分割: 同じ文字の時刻 → なし。数として読めなくても、文字が同じなら同じ", () => {
      expect(fieldHint("06:00", "06:00")).toBeUndefined();
    });
  });
  describe("基準が使っていなかった欄は、そう知らせる", () => {
    it("同値分割: 基準の中身がない → 「基準では使っていない。」", () => {
      expect(fieldHint(undefined, "1")).toBe("基準では使っていない。");
    });
  });
});

describe("toggleHint", () => {
  describe("基準と違う切り替えにだけ、基準の向きを出す", () => {
    it("デシジョンテーブル: 入と切の 4 通り → 同じならなし、違えば基準の向き", () => {
      expect([
        toggleHint(true, true),
        toggleHint(false, false),
        toggleHint(true, false),
        toggleHint(false, true),
      ]).toEqual([undefined, undefined, "基準は入", "基準は切"]);
    });
  });
});
