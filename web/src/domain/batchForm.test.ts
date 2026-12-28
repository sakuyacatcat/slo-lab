import { describe, expect, it } from "vitest";
import {
  BATCH_TEXT_FIELDS,
  batchDraftOf,
  batchFieldAt,
  batchFieldsInUse,
  batchInputOf,
} from "./batchForm";
import { batchInput } from "./sample";

const defaults = batchDraftOf(batchInput);

describe("batchDraftOf", () => {
  describe("入力を、入力欄の文字列と切り替えにする", () => {
    it("同値分割: 見本の入力 → 数はそのまま、時刻は時:分、間隔があるので checkpoint は入", () => {
      expect(defaults).toEqual({
        records: "1000000",
        workers: "3",
        recordsPerSecond: "30",
        checkpointInterval: "1000",
        start: "00:30",
        deadline: "06:00",
        visibilityTimeout: "120",
        maxAttempts: 5,
        checkpoint: true,
        ownTimeout: false,
        idempotent: true,
        ackAfterWrite: true,
        serviceVaries: false,
        scenes: {
          scenes: [
            { load: "backlog", faults: [] },
            {
              load: "backlog",
              faults: [
                {
                  fault: "processorCrash",
                  when: "sweep",
                  time: "60",
                  points: "8",
                },
              ],
            },
          ],
          crashes: "1",
          storeFailures: "0",
          estimate: false,
          crashesPerYear: "12",
          storeFailuresPerYear: "0",
          onTimePercent: "99",
          mix: false,
          peakPercent: "10",
        },
      });
    });
    it("同値分割: 処理時間がばらつく入力 → 「ばらつく」が入", () => {
      expect(
        batchDraftOf({ ...batchInput, varying_service: true }).serviceVaries,
      ).toBe(true);
    });
    it("デシジョンテーブル: 目標 0.995 と頻度がある、目標だけ、頻度だけ → 見積もるが入で欄にその値、切、切", () => {
      const rates = { processor_crashes: 24, store_failures: 0.5 };
      const both = batchDraftOf({
        ...batchInput,
        on_time: 0.995,
        faults_per_year: rates,
      }).scenes;
      expect([
        both.estimate,
        both.onTimePercent,
        both.crashesPerYear,
        both.storeFailuresPerYear,
      ]).toEqual([true, "99.5", "24", "0.5"]);
      expect(
        batchDraftOf({ ...batchInput, on_time: 0.995 }).scenes.estimate,
      ).toBe(false);
      expect(
        batchDraftOf({ ...batchInput, faults_per_year: rates }).scenes.estimate,
      ).toBe(false);
    });
    it("同値分割: ack を先に返す入力 → 「書き込んでから ack を返す」が切", () => {
      expect(
        batchDraftOf({ ...batchInput, ack_before_write: true }).ackAfterWrite,
      ).toBe(false);
    });
    it("デシジョンテーブル: 間隔が null で再配信が 300 秒、間隔が 500 で再配信が null → 切り替えと、使わない欄の既定の値", () => {
      const without = batchDraftOf({
        ...batchInput,
        checkpoint_interval: null,
        visibility_timeout: 300,
      });
      const withInterval = batchDraftOf({
        ...batchInput,
        checkpoint_interval: 500,
      });
      expect([
        without.checkpoint,
        without.checkpointInterval,
        without.ownTimeout,
        without.visibilityTimeout,
      ]).toEqual([false, "1000", true, "300"]);
      expect([
        withInterval.checkpoint,
        withInterval.checkpointInterval,
        withInterval.ownTimeout,
        withInterval.visibilityTimeout,
      ]).toEqual([true, "500", false, "120"]);
    });
  });
});

describe("batchFieldsInUse", () => {
  describe("切り替えを外した欄を、読まれる欄から外す", () => {
    it("デシジョンテーブル: 2 つの切り替えの 4 通り → 外した切り替えの欄だけがない", () => {
      const without = (checkpoint: boolean, ownTimeout: boolean) =>
        BATCH_TEXT_FIELDS.filter(
          (field) =>
            !batchFieldsInUse({ checkpoint, ownTimeout }).includes(field),
        );
      expect([
        without(true, true),
        without(true, false),
        without(false, true),
        without(false, false),
      ]).toEqual([
        [],
        ["visibilityTimeout"],
        ["checkpointInterval"],
        ["checkpointInterval", "visibilityTimeout"],
      ]);
    });
  });
});

describe("batchInputOf", () => {
  describe("入力欄の中身を、テンプレートの入力にする", () => {
    it("同値分割: 見本から作った入力欄 → 見本の入力に戻る", () => {
      expect(batchInputOf(defaults)).toEqual({ kind: "ok", value: batchInput });
    });
    it("同値分割: 見本の入力欄 → 項目の並びも見本の入力と同じ。URL に書く JSON が変わらない", () => {
      const result = batchInputOf(defaults);
      expect(result.kind === "ok" && JSON.stringify(result.value)).toBe(
        JSON.stringify(batchInput),
      );
    });
    it("デシジョンテーブル: checkpoint を外す、再配信を自分で決める → 間隔が null、再配信がその秒数", () => {
      expect(batchInputOf({ ...defaults, checkpoint: false })).toEqual({
        kind: "ok",
        value: { ...batchInput, checkpoint_interval: null },
      });
      expect(
        batchInputOf({
          ...defaults,
          ownTimeout: true,
          visibilityTimeout: "300.5",
        }),
      ).toEqual({
        kind: "ok",
        value: { ...batchInput, visibility_timeout: 300.5 },
      });
    });
    it("同値分割: 場面を障害なしの 1 つにして、上限を Storage の障害 1 回にする → その場面と上限の入力", () => {
      expect(
        batchInputOf({
          ...defaults,
          scenes: {
            scenes: [{ load: "backlog", faults: [] }],
            crashes: "1",
            storeFailures: "1",
            estimate: false,
            crashesPerYear: "12",
            storeFailuresPerYear: "0",
            onTimePercent: "99",
            mix: false,
            peakPercent: "10",
          },
        }),
      ).toEqual({
        kind: "ok",
        value: {
          ...batchInput,
          scenarios: [{ load: "backlog", faults: [] }],
          faults: { processor_crashes: 1, store_failures: 1 },
        },
      });
    });
    it("同値分割: 件数の欄と、場面の上限の欄が読めない → 欄の名前と、場面の中の場所を並べる", () => {
      expect(
        batchInputOf({
          ...defaults,
          records: "",
          scenes: { ...defaults.scenes, crashes: "" },
        }),
      ).toEqual({
        kind: "err",
        error: ["records", "faults.processor_crashes"],
      });
    });
    it("同値分割: 場面の上限の欄だけが読めない → 場面の中の場所だけを並べる", () => {
      expect(
        batchInputOf({
          ...defaults,
          scenes: { ...defaults.scenes, storeFailures: "x" },
        }),
      ).toEqual({ kind: "err", error: ["faults.store_failures"] });
    });
    it("同値分割: 場面と上限を持たない入力 → 場面なし、上限 0 回の入力欄", () => {
      expect(
        batchDraftOf({ ...batchInput, scenarios: null, faults: null }).scenes,
      ).toEqual({
        scenes: [],
        crashes: "0",
        storeFailures: "0",
        estimate: false,
        crashesPerYear: "12",
        storeFailuresPerYear: "0",
        onTimePercent: "99",
        mix: false,
        peakPercent: "10",
      });
    });
    it("デシジョンテーブル: 見積もるを入れて目標 99.5%、年に 24 回と 0.5 回、切 → 目標と頻度のある入力、どちらの項目もない入力", () => {
      const on = batchInputOf({
        ...defaults,
        scenes: {
          ...defaults.scenes,
          estimate: true,
          onTimePercent: "99.5",
          crashesPerYear: "24",
          storeFailuresPerYear: "0.5",
        },
      });
      expect(on).toEqual({
        kind: "ok",
        value: {
          ...batchInput,
          on_time: 0.995,
          faults_per_year: { processor_crashes: 24, store_failures: 0.5 },
        },
      });
      // エンジンが書く JSON と、項目の並びも同じにする。目標、頻度の順で、最後に置く。
      expect(on.kind === "ok" && Object.keys(on.value).slice(-2)).toEqual([
        "on_time",
        "faults_per_year",
      ]);
      const off = batchInputOf(defaults);
      expect(off.kind === "ok" && Object.keys(off.value)).not.toContain(
        "on_time",
      );
      expect(off.kind === "ok" && Object.keys(off.value)).not.toContain(
        "faults_per_year",
      );
    });
    it("デシジョンテーブル: 目標の欄が空で、見積もるが入、切 → 目標の場所を並べる、読まないので誤りにしない", () => {
      const empty = { ...defaults.scenes, onTimePercent: "" };
      expect(
        batchInputOf({ ...defaults, scenes: { ...empty, estimate: true } }),
      ).toEqual({ kind: "err", error: ["slos[0].on_time"] });
      expect(
        batchInputOf({ ...defaults, scenes: { ...empty, estimate: false } })
          .kind,
      ).toBe("ok");
    });
    it("同値分割: 「ばらつく」を入れる → 処理時間がばらつく入力", () => {
      expect(batchInputOf({ ...defaults, serviceVaries: true })).toEqual({
        kind: "ok",
        value: { ...batchInput, varying_service: true },
      });
    });
    it("同値分割: 「書き込んでから ack を返す」を外す → ack を先に返す入力", () => {
      expect(batchInputOf({ ...defaults, ackAfterWrite: false })).toEqual({
        kind: "ok",
        value: { ...batchInput, ack_before_write: true },
      });
    });
    it("同値分割: 時刻を 01:15:30 と 30:00 に書く → 4530 秒と 108000 秒", () => {
      const input = batchInputOf({
        ...defaults,
        start: "01:15:30",
        deadline: "30:00",
      });
      expect(
        input.kind === "ok" && [input.value.start, input.value.deadline],
      ).toEqual([4530, 108_000]);
    });
    it("同値分割: 範囲の外の数 (0 台、小数の records) → 断らずに、そのまま入力にする", () => {
      const input = batchInputOf({ ...defaults, workers: "0", records: "1.5" });
      expect(
        input.kind === "ok" && [input.value.workers, input.value.records],
      ).toEqual([0, 1.5]);
    });
  });
  describe("数や時刻として読めない欄を、欄の順に並べて断る", () => {
    it("デシジョンテーブル: 空の records、文字の速さ、数だけの開始、分が 60 の期限 → その 4 つの欄", () => {
      expect(
        batchInputOf({
          ...defaults,
          records: "",
          recordsPerSecond: "速い",
          start: "1800",
          deadline: "05:60",
        }),
      ).toEqual({
        kind: "err",
        error: ["records", "recordsPerSecond", "start", "deadline"],
      });
    });
    it("デシジョンテーブル: 読めない間隔と再配信で、切り替えを入れる、外す → 入れた欄だけを断る", () => {
      const unreadable = { checkpointInterval: "", visibilityTimeout: "x" };
      expect(
        batchInputOf({
          ...defaults,
          ...unreadable,
          checkpoint: true,
          ownTimeout: true,
        }),
      ).toEqual({
        kind: "err",
        error: ["checkpointInterval", "visibilityTimeout"],
      });
      expect(
        batchInputOf({
          ...defaults,
          ...unreadable,
          checkpoint: false,
          ownTimeout: false,
        }).kind,
      ).toBe("ok");
    });
  });
});

describe("batchFieldAt", () => {
  describe("誤りの場所を、入力欄に結び付ける", () => {
    it("デシジョンテーブル: 入力の 8 つの項目の名前 → それぞれの入力欄", () => {
      expect(
        [
          "records",
          "workers",
          "records_per_second",
          "checkpoint_interval",
          "start",
          "deadline",
          "visibility_timeout",
          "max_attempts",
        ].map(batchFieldAt),
      ).toEqual([
        "records",
        "workers",
        "recordsPerSecond",
        "checkpointInterval",
        "start",
        "deadline",
        "visibilityTimeout",
        "maxAttempts",
      ]);
    });
    it("デシジョンテーブル: 作った構成の中の期限と再配信、Item の数、知らない名前 → 期限、再配信、なし、なし", () => {
      expect(
        [
          "slos[0].deadline",
          "stage.delivery.redelivery.timeout",
          "workload.items",
          "toString",
        ].map(batchFieldAt),
      ).toEqual(["deadline", "visibilityTimeout", undefined, undefined]);
    });
  });
});
