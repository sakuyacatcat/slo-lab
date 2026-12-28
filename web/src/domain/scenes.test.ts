import { fc, test } from "@fast-check/vitest";
import { describe, expect, it } from "vitest";
import { batchSpec, webSpec } from "./sample";
import {
  type FaultDraft,
  NEW_FAULT,
  type ScenesDraft,
  isScenePath,
  percentOf,
  sameScenes,
  scenePath,
  scenesDraftOf,
  scenesOf,
} from "./scenes";

/** 停止を 8 通りの時刻で試す障害。使わない時刻の欄は 60。 */
const sweep: FaultDraft = {
  fault: "processorCrash",
  when: "sweep",
  time: "60",
  points: "8",
};

/** 見本の batch の構成の場面。障害なしと、停止を 8 通りで試す場面。 */
const batchDraft: ScenesDraft = {
  scenes: [
    { load: "backlog", faults: [] },
    { load: "backlog", faults: [sweep] },
  ],
  crashes: "1",
  storeFailures: "0",
  estimate: false,
  crashesPerYear: "12",
  storeFailuresPerYear: "1",
  onTimePercent: "99",
  mix: false,
  peakPercent: "10",
};

describe("scenesDraftOf", () => {
  describe("場面と上限を、入力欄の文字列にする", () => {
    it("同値分割: 見本の batch の構成 → 2 場面。試す数は 8、使わない時刻の欄は 60", () => {
      expect(scenesDraftOf(batchSpec)).toEqual(batchDraft);
    });
    it("同値分割: 12.5 秒に Storage の障害、上限 2 回と 1,000 回 → 時刻は 12.5、使わない試す数の欄は 8、上限はコンマなしの 1000", () => {
      expect(
        scenesDraftOf({
          scenarios: [
            {
              load: "peak",
              faults: [
                { fault: "storeFailure", at: { kind: "at", time: 12.5 } },
              ],
            },
          ],
          faults: { processor_crashes: 2, store_failures: 1000 },
        }),
      ).toEqual({
        scenes: [
          {
            load: "peak",
            faults: [
              { fault: "storeFailure", when: "at", time: "12.5", points: "8" },
            ],
          },
        ],
        crashes: "2",
        storeFailures: "1000",
        estimate: false,
        crashesPerYear: "12",
        storeFailuresPerYear: "1",
        onTimePercent: "99",
        mix: false,
        peakPercent: "10",
      });
    });
  });
});

describe("scenesDraftOf", () => {
  describe("頻度のある構成だけ、見積もるを入にする", () => {
    it("デシジョンテーブル: 頻度が年に 24 回と 0.5 回、頻度なし → 入でその値、切で 12 と 1", () => {
      const rated = scenesDraftOf({
        ...batchSpec,
        faults_per_year: { processor_crashes: 24, store_failures: 0.5 },
      });
      expect([
        rated.estimate,
        rated.crashesPerYear,
        rated.storeFailuresPerYear,
      ]).toEqual([true, "24", "0.5"]);
      const plain = scenesDraftOf(batchSpec);
      expect([
        plain.estimate,
        plain.crashesPerYear,
        plain.storeFailuresPerYear,
      ]).toEqual([false, "12", "1"]);
    });
    it("デシジョンテーブル: batch で目標がない、0.995 → 目標の欄は 99、99.5", () => {
      expect([
        scenesDraftOf(batchSpec, { onTime: undefined }).onTimePercent,
        scenesDraftOf(batchSpec, { onTime: 0.995 }).onTimePercent,
      ]).toEqual(["99", "99.5"]);
    });
    it("デシジョンテーブル: 頻度のない構成で、Web、batch → 保存先の障害の欄は 1、0。batch の場面は保存先の障害を試さない", () => {
      const rates = (draft: ScenesDraft) => [
        draft.crashesPerYear,
        draft.storeFailuresPerYear,
      ];
      expect(rates(scenesDraftOf(webSpec))).toEqual(["12", "1"]);
      expect(rates(scenesDraftOf(batchSpec, { onTime: undefined }))).toEqual([
        "12",
        "0",
      ]);
    });
  });
});

describe("scenesOf", () => {
  describe("見積もるが入のときだけ、頻度を読んで項目にする", () => {
    it("デシジョンテーブル: 入で 24 と 0.5、切で 24 と 0.5 → 頻度の項目がある、項目そのものがない", () => {
      const written = {
        ...batchDraft,
        crashesPerYear: "24",
        storeFailuresPerYear: "0.5",
      };
      const on = scenesOf({ ...written, estimate: true });
      expect(on.kind === "ok" && on.value.faults_per_year).toEqual({
        processor_crashes: 24,
        store_failures: 0.5,
      });
      const off = scenesOf({ ...written, estimate: false });
      expect(off.kind === "ok" && Object.keys(off.value)).toEqual([
        "scenarios",
        "faults",
      ]);
    });
    it("デシジョンテーブル: 頻度の欄が 2 つとも空で、入、切 → 2 つの場所を並べる、読まないので誤りにしない", () => {
      const empty = {
        ...batchDraft,
        crashesPerYear: "",
        storeFailuresPerYear: " ",
      };
      expect(scenesOf({ ...empty, estimate: true })).toEqual({
        kind: "err",
        error: [
          "faults_per_year.processor_crashes",
          "faults_per_year.store_failures",
        ],
      });
      expect(scenesOf({ ...empty, estimate: false }).kind).toBe("ok");
    });
  });
});

describe("scenesOf", () => {
  describe("入力欄の中身を、場面と上限にする", () => {
    it("同値分割: 見本の batch の入力欄 → 見本の構成の場面と上限", () => {
      expect(scenesOf(batchDraft)).toEqual({
        kind: "ok",
        value: { scenarios: batchSpec.scenarios, faults: batchSpec.faults },
      });
    });
    it("デシジョンテーブル: 決めた時刻、時刻を変えて試す → 時刻の欄だけ、試す数の欄だけを読む", () => {
      const fault: FaultDraft = {
        fault: "storeFailure",
        when: "at",
        time: "30",
        points: "4",
      };
      const at = (when: FaultDraft["when"]) => {
        const result = scenesOf({
          ...batchDraft,
          scenes: [{ load: "backlog", faults: [{ ...fault, when }] }],
        });
        return result.kind === "ok"
          ? result.value.scenarios[0]?.faults[0]?.at
          : undefined;
      };
      expect(at("at")).toEqual({ kind: "at", time: 30 });
      expect(at("sweep")).toEqual({ kind: "sweep", points: 4 });
    });
    it("同値分割: 足したばかりの障害 → 60 秒に処理役の停止", () => {
      expect(
        scenesOf({
          ...batchDraft,
          scenes: [{ load: "peak", faults: [NEW_FAULT] }],
        }),
      ).toEqual({
        kind: "ok",
        value: {
          scenarios: [
            {
              load: "peak",
              faults: [
                { fault: "processorCrash", at: { kind: "at", time: 60 } },
              ],
            },
          ],
          faults: batchSpec.faults,
        },
      });
    });
    test.prop([fc.constantFrom(webSpec, batchSpec)])(
      "性質: 見本の構成の場面 → 入力欄にして戻すと、同じ場面と上限",
      (spec) => {
        expect(scenesOf(scenesDraftOf(spec))).toEqual({
          kind: "ok",
          value: { scenarios: spec.scenarios, faults: spec.faults },
        });
      },
    );
  });
  describe("数として読めない欄を、エンジンの誤りと同じ書き方の場所で並べる", () => {
    it("デシジョンテーブル: 上限 2 つ、2 つ目の場面の 1 つ目の時刻、3 つ目の場面の 2 つ目の試す数が空 → 4 つの場所。使わない欄が空でも並べない", () => {
      expect(
        scenesOf({
          scenes: [
            { load: "backlog", faults: [] },
            { load: "backlog", faults: [{ ...sweep, when: "at", time: "" }] },
            {
              load: "backlog",
              faults: [
                { ...sweep, time: "" },
                { ...sweep, points: "いくつか" },
              ],
            },
          ],
          crashes: " ",
          storeFailures: "",
          estimate: false,
          crashesPerYear: "12",
          storeFailuresPerYear: "1",
          onTimePercent: "99",
          mix: false,
          peakPercent: "10",
        }),
      ).toEqual({
        kind: "err",
        error: [
          "faults.processor_crashes",
          "faults.store_failures",
          "scenarios[1].faults[0].at",
          "scenarios[2].faults[1].at.points",
        ],
      });
    });
  });
});

describe("scenesOf", () => {
  describe("見積もるときに混ぜるが入なら、ピークが占める時間の割合を項目にする", () => {
    const written = { ...batchDraft, estimate: true, peakPercent: "8.33" };
    it("デシジョンテーブル: 混ぜるが入、切 → 0.0833 の項目がある、項目そのものがない。頻度のあとに置く", () => {
      const on = scenesOf({ ...written, mix: true });
      expect(on.kind === "ok" && on.value.peak_share).toBe(0.0833);
      expect(on.kind === "ok" && Object.keys(on.value)).toEqual([
        "scenarios",
        "faults",
        "faults_per_year",
        "peak_share",
      ]);
      const off = scenesOf({ ...written, mix: false });
      expect(off.kind === "ok" && Object.keys(off.value)).not.toContain(
        "peak_share",
      );
    });
    it("同値分割: 混ぜるが入で、見積もるが切 → 項目はない。混ぜるのは、見積もるときだけである", () => {
      const result = scenesOf({ ...written, estimate: false, mix: true });
      expect(result.kind === "ok" && Object.keys(result.value)).toEqual([
        "scenarios",
        "faults",
      ]);
    });
    it("デシジョンテーブル: 割合の欄が空で、混ぜるが入、切、見積もるが切 → 場所を並べる、誤りにしない、誤りにしない", () => {
      const empty = { ...written, peakPercent: "" };
      expect(scenesOf({ ...empty, mix: true })).toEqual({
        kind: "err",
        error: ["peak_share"],
      });
      expect(scenesOf({ ...empty, mix: false }).kind).toBe("ok");
      expect(scenesOf({ ...empty, mix: true, estimate: false }).kind).toBe(
        "ok",
      );
    });
  });
});

describe("scenesDraftOf", () => {
  describe("ピークの割合のある構成だけ、混ぜるを入にする", () => {
    it("デシジョンテーブル: 割合が 0.0833、割合なし → 入で 8.33、切で 10", () => {
      const mixed = scenesDraftOf({ ...webSpec, peak_share: 0.0833 });
      expect([mixed.mix, mixed.peakPercent]).toEqual([true, "8.33"]);
      const plain = scenesDraftOf(webSpec);
      expect([plain.mix, plain.peakPercent]).toEqual([false, "10"]);
    });
  });
});

describe("percentOf", () => {
  describe("百分率で書いた欄を、端数のない割合にする", () => {
    it("デシジョンテーブル: 99.9、99、0、100.5 → 0.999、0.99、0、1.005", () => {
      expect(["99.9", "99", "0", "100.5"].map(percentOf)).toEqual([
        0.999, 0.99, 0, 1.005,
      ]);
    });
    it("デシジョンテーブル: 空、空白、数でない文字 → undefined", () => {
      expect(["", " ", "九十九"].map(percentOf)).toEqual([
        undefined,
        undefined,
        undefined,
      ]);
    });
  });
});

describe("scenePath", () => {
  describe("場面の中の場所を、エンジンの誤りと同じ書き方で作る", () => {
    it("同値分割: 3 つ目の場面、その 2 つ目の障害 → 添字は 0 から数える", () => {
      expect([
        scenePath.load(2),
        scenePath.faults(2),
        scenePath.at(2, 1),
        scenePath.points(2, 1),
        scenePath.crashes,
        scenePath.storeFailures,
        scenePath.crashesPerYear,
        scenePath.storeFailuresPerYear,
      ]).toEqual([
        "scenarios[2].load",
        "scenarios[2].faults",
        "scenarios[2].faults[1].at",
        "scenarios[2].faults[1].at.points",
        "faults.processor_crashes",
        "faults.store_failures",
        "faults_per_year.processor_crashes",
        "faults_per_year.store_failures",
      ]);
    });
  });
});

describe("isScenePath", () => {
  describe("場面の編集欄が、下に誤りを出せる場所だけを認める", () => {
    it("デシジョンテーブル: 場面の負荷、障害の並び、時刻、試す数、上限 2 つ → true", () => {
      expect(
        [
          "scenarios[0].load",
          "scenarios[10].faults",
          "scenarios[0].faults[3].at",
          "scenarios[0].faults[3].at.points",
          "faults.processor_crashes",
          "faults.store_failures",
          "faults_per_year.processor_crashes",
          "faults_per_year.store_failures",
          "slos[0].on_time",
          "peak_share",
        ].map(isScenePath),
      ).toEqual(Array.from({ length: 10 }, () => true));
    });
    it("デシジョンテーブル: 場面の並び全体、ほかの項目、前後に余分のある場所 → false", () => {
      expect(
        [
          "scenarios",
          "scenarios[0]",
          "faults",
          "workload.peak",
          "scenarios[0].faults[0]",
          "scenarios[0].faults[0].at.time",
          "x.scenarios[0].load",
          "scenarios[0].loads",
          "scenarios[a].load",
          "faults.processor_crashes.x",
          "faults_per_year",
          "faults_per_year.processor_crashes.x",
          "slos[1].on_time",
          "slos[0].deadline",
          "peak_share.x",
          "workload.peak_share",
        ].map(isScenePath),
      ).toEqual(Array.from({ length: 16 }, () => false));
    });
  });
});

describe("sameScenes", () => {
  describe("同じ場面と上限を表す入力欄どうしを、同じとみなす", () => {
    it("デシジョンテーブル: 同じ中身、使わない欄だけが違う、数の書き方だけが違う → true", () => {
      expect(sameScenes(batchDraft, batchDraft)).toBe(true);
      expect(
        sameScenes(batchDraft, {
          ...batchDraft,
          scenes: [
            { load: "backlog", faults: [] },
            { load: "backlog", faults: [{ ...sweep, time: "999" }] },
          ],
        }),
      ).toBe(true);
      expect(sameScenes(batchDraft, { ...batchDraft, crashes: "1.0" })).toBe(
        true,
      );
    });
    it("デシジョンテーブル: 場面が 1 つ少ない、試す数が違う、上限が違う、障害の種類が違う → false", () => {
      const others: ScenesDraft[] = [
        { ...batchDraft, scenes: batchDraft.scenes.slice(0, 1) },
        {
          ...batchDraft,
          scenes: [
            { load: "backlog", faults: [] },
            { load: "backlog", faults: [{ ...sweep, points: "4" }] },
          ],
        },
        { ...batchDraft, storeFailures: "1" },
        {
          ...batchDraft,
          scenes: [
            { load: "backlog", faults: [] },
            { load: "backlog", faults: [{ ...sweep, fault: "storeFailure" }] },
          ],
        },
      ];
      expect(others.map((other) => sameScenes(batchDraft, other))).toEqual([
        false,
        false,
        false,
        false,
      ]);
    });
    it("デシジョンテーブル: 見積もるが入で目標だけが違う、切で目標だけが違う → false、true", () => {
      const other = { ...batchDraft, onTimePercent: "95" };
      expect(
        sameScenes(
          { ...batchDraft, estimate: true },
          { ...other, estimate: true },
        ),
      ).toBe(false);
      expect(sameScenes(batchDraft, other)).toBe(true);
    });
    it("デシジョンテーブル: 見積もるが切で頻度の欄だけが違う、入で頻度が違う、入と切 → true、false、false", () => {
      const other = { ...batchDraft, crashesPerYear: "99" };
      expect(sameScenes(batchDraft, other)).toBe(true);
      expect(
        sameScenes(
          { ...batchDraft, estimate: true },
          { ...other, estimate: true },
        ),
      ).toBe(false);
      expect(sameScenes(batchDraft, { ...batchDraft, estimate: true })).toBe(
        false,
      );
    });
    it("デシジョンテーブル: 読めない欄があり、書かれた文字が同じ、違う → true、false", () => {
      const unreadable = { ...batchDraft, crashes: "" };
      expect(sameScenes(unreadable, { ...unreadable })).toBe(true);
      expect(sameScenes(unreadable, batchDraft)).toBe(false);
    });
  });
});
