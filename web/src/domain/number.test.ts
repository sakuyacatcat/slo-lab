import { fc, test } from "@fast-check/vitest";
import { describe, expect, it } from "vitest";
import {
  clock,
  count,
  decimal,
  dividedBy,
  percent,
  secondsOfClock,
  share,
} from "./number";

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

describe("dividedBy", () => {
  describe("入力欄の数を割り、割り算の端数を落とす", () => {
    it("デシジョンテーブル: 99.9 と 99.99 と 99.95 を 100 で割る → 0.999 と 0.9999 と 0.9995。素の割り算は 0.9990000000000001 になる", () => {
      expect(99.9 / 100).toBe(0.999_000_000_000_000_1);
      expect(
        [99.9, 99.99, 99.95].map((value) => dividedBy(value, 100)),
      ).toEqual([0.999, 0.9999, 0.9995]);
    });
    it("同値分割: 300 と 33 を 1000 で割る → 0.3 と 0.033", () => {
      expect([dividedBy(300, 1000), dividedBy(33, 1000)]).toEqual([0.3, 0.033]);
    });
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

describe("clock", () => {
  describe("0 時から数えた秒数を、時と分の時刻にする。秒が 0 でなければ秒も書く", () => {
    it("境界値: 0 秒、59 秒、60 秒、3599 秒、3600 秒 → 00:00、00:00:59、00:01、00:59:59、01:00", () => {
      expect([0, 59, 60, 3599, 3600].map(clock)).toEqual([
        "00:00",
        "00:00:59",
        "00:01",
        "00:59:59",
        "01:00",
      ]);
    });
    it("同値分割: 既定の batch の最悪の完了 18133.33 秒と、期限 21600 秒 → 05:02:13 と 06:00", () => {
      expect([clock(18_133.333_333), clock(21_600)]).toEqual([
        "05:02:13",
        "06:00",
      ]);
    });
    it("境界値: 24 時間ちょうどと、100 時間 → 24:00 と 100:00", () => {
      expect([clock(86_400), clock(360_000)]).toEqual(["24:00", "100:00"]);
    });
  });
});

describe("secondsOfClock", () => {
  describe("時刻の文字列を、0 時から数えた秒数にする", () => {
    it("デシジョンテーブル: 時と分、秒つき、時が 1 桁、前後に空白 → その秒数", () => {
      expect(
        ["06:00", "05:02:13", "5:02", " 00:30 "].map(secondsOfClock),
      ).toEqual([21_600, 18_133, 18_120, 1800]);
    });
    it("境界値: 分が 59 と 60 → 3540 秒と、読めない", () => {
      expect([secondsOfClock("00:59"), secondsOfClock("00:60")]).toEqual([
        3540,
        undefined,
      ]);
    });
    it("同値分割: 数だけ、空、分が 1 桁、負の時、文字 → 読めない", () => {
      expect(["1800", "", "6:0", "-1:00", "6 時"].map(secondsOfClock)).toEqual([
        undefined,
        undefined,
        undefined,
        undefined,
        undefined,
      ]);
    });
    test.prop([fc.integer({ min: 0, max: 35_999_999 })])(
      "性質: 9999 時間までの任意の秒数 → clock にして読み戻すと、元の秒数",
      (seconds) => {
        expect(secondsOfClock(clock(seconds))).toBe(seconds);
      },
    );
  });
});
