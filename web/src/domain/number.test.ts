import { fc, test } from "@fast-check/vitest";
import { describe, expect, it } from "vitest";
import { count, decimal, percent, share } from "./number";

describe("count", () => {
  describe("整数に丸め、3 桁ごとにコンマを入れる", () => {
    it("境界値: 999 と 1000 → 999 と 1,000", () => {
      expect([count(999), count(1000)]).toEqual(["999", "1,000"]);
    });
    it("同値分割: 1234567 と 259199.99999997145 → 1,234,567 と 259,200", () => {
      expect([count(1_234_567), count(259_199.999_999_971_45)]).toEqual([
        "1,234,567",
        "259,200",
      ]);
    });
    it("同値分割: -1234.6 と -0.4 → -1,235 と 0", () => {
      expect([count(-1234.6), count(-0.4)]).toEqual(["-1,235", "0"]);
    });
    test.prop([fc.integer()])(
      "性質: 任意の整数 → コンマを除くと、その整数の 10 進の表記",
      (value) => {
        expect(count(value).replaceAll(",", "")).toBe(String(value));
      },
    );
  });
});

describe("decimal", () => {
  describe("小数点以下の桁を決めた数に丸め、末尾の 0 を落とす", () => {
    it("同値分割: 2 桁で 21.599999999997618 と 5 → 21.6 と 5", () => {
      expect([decimal(1295.999_999_999_857_2 / 60, 2), decimal(5, 2)]).toEqual([
        "21.6",
        "5",
      ]);
    });
    it("境界値: 2 桁で 0.004 と 0.006 → 0 と 0.01", () => {
      expect([decimal(0.004, 2), decimal(0.006, 2)]).toEqual(["0", "0.01"]);
    });
    it("同値分割: 9 桁で 0.1 + 0.2 と 0.3 × 1000 → 0.3 と 300", () => {
      expect([decimal(0.1 + 0.2, 9), decimal(0.3 * 1000, 9)]).toEqual([
        "0.3",
        "300",
      ]);
    });
  });
});

describe("percent", () => {
  describe("割合を、小数点以下 2 桁までのパーセントにする", () => {
    it("境界値: 0 と 1 → 0% と 100%", () => {
      expect([percent(0), percent(1)]).toEqual(["0%", "100%"]);
    });
    it("同値分割: 0.9995 と 0.21704 → 99.95% と 21.7%", () => {
      expect([percent(0.9995), percent(0.217_04)]).toEqual(["99.95%", "21.7%"]);
    });
  });
});

describe("share", () => {
  describe("全体のうちの一部を、パーセントにする", () => {
    it("同値分割: 8 のうち 3 → 37.5%", () => {
      expect(share(3, 8)).toBe("37.5%");
    });
  });
});
