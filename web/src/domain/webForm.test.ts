import { fc, test } from "@fast-check/vitest";
import { describe, expect, it } from "vitest";
import type { Spec } from "../generated/Spec";
import { webSpec } from "./sample";
import { scenesDraftOf } from "./scenes";
import {
  type WebDraft,
  draftOf,
  fieldAt,
  fieldsInUse,
  specOf,
  violationText,
} from "./webForm";

/** 見本の `Spec` を入力欄にしたもの。 */
const draft: WebDraft = {
  normal: "200",
  peak: "300",
  replicas: "5",
  concurrency: "3",
  processingMs: "20",
  timeoutSeconds: "1",
  failoverSeconds: "30",
  lagSeconds: "1",
  availabilityPercent: "99.95",
  windowDays: "30",
  latencyMs: "300",
  latencyPercent: "99",
  maxAttempts: 2,
  db: "sync",
  idempotent: true,
  ackAfterWrite: true,
  serviceVaries: true,
  scenes: scenesDraftOf(webSpec),
};

const specFrom = (changed: Partial<WebDraft>): Spec | undefined => {
  const result = specOf({ ...draft, ...changed }, webSpec);
  return result.kind === "ok" ? result.value : undefined;
};

describe("draftOf", () => {
  describe("Web テンプレートの Spec を、利用者の単位の入力欄にする", () => {
    it("同値分割: 見本の Spec → ミリ秒、パーセント、日に直した欄", () => {
      expect(draftOf(webSpec)).toEqual({ kind: "ok", value: draft });
    });
    it("同値分割: 処理時間が 25 ms で一定の Spec → 欄は 25 で、「ばらつく」が切", () => {
      const result = draftOf({
        ...webSpec,
        stage: {
          ...webSpec.stage,
          pool: {
            ...webSpec.stage.pool,
            service: { kind: "fixed", time: 0.025 },
          },
        },
      });
      expect(
        result.kind === "ok" && [
          result.value.processingMs,
          result.value.serviceVaries,
        ],
      ).toEqual(["25", false]);
    });
    it("同値分割: response を先に返す Spec → 「書き込んでから返す」が切", () => {
      const result = draftOf({
        ...webSpec,
        stage: {
          ...webSpec.stage,
          delivery: {
            ...webSpec.stage.delivery,
            ack: { kind: "beforeEffect" },
          },
        },
      });
      expect(result.kind === "ok" && result.value.ackAfterWrite).toBe(false);
    });
    it("デシジョンテーブル: DB が 1 台と、遅れ 2.5 秒の非同期複製 → 組み方と、使わない欄の既定の値", () => {
      const store = webSpec.stage.store;
      const withNodes = (nodes: typeof store.nodes) =>
        draftOf({
          ...webSpec,
          stage: { ...webSpec.stage, store: { ...store, nodes } },
        });
      expect(withNodes({ kind: "single" })).toEqual({
        kind: "ok",
        value: {
          ...draft,
          db: "single",
          failoverSeconds: "30",
          lagSeconds: "1",
        },
      });
      expect(
        withNodes({
          kind: "standby",
          replication: { kind: "async", lag: 2.5 },
          failover: 45,
        }),
      ).toEqual({
        kind: "ok",
        value: {
          ...draft,
          db: "async",
          failoverSeconds: "45",
          lagSeconds: "2.5",
        },
      });
    });
  });
  describe("Web テンプレートが作らない形の Spec を断る", () => {
    it("デシジョンテーブル: 負荷、再送、SLO の並びのどれかが違う 5 通り → notWebTemplate", () => {
      const { stage, slos } = webSpec;
      const [availability, latency] = slos;
      const others: Spec[] = [
        { ...webSpec, workload: { kind: "backlog", items: 3, start: 0 } },
        {
          ...webSpec,
          stage: {
            ...stage,
            delivery: {
              ...stage.delivery,
              redelivery: { kind: "visibility", timeout: 1 },
            },
          },
        },
        { ...webSpec, slos: [] },
        { ...webSpec, slos: slos.toReversed() },
        {
          ...webSpec,
          slos: [...slos, { kind: "completion", deadline: 1 }],
        },
      ];
      expect(availability?.kind).toBe("availability");
      expect(latency?.kind).toBe("latency");
      expect(others.map(draftOf)).toEqual(
        others.map(() => ({ kind: "err", error: "notWebTemplate" })),
      );
    });
  });
});

describe("fieldsInUse", () => {
  describe("DB の組み方で読まれる欄だけを並べる", () => {
    it("デシジョンテーブル: 1 台、同期、非同期 → failover と遅れを両方外す、遅れだけ外す、全部", () => {
      const without = (...unused: string[]) =>
        Object.keys(draft).filter(
          (field) =>
            ![
              "maxAttempts",
              "db",
              "idempotent",
              "ackAfterWrite",
              "serviceVaries",
              "scenes",
              ...unused,
            ].includes(field),
        );
      expect([
        fieldsInUse("single"),
        fieldsInUse("sync"),
        fieldsInUse("async"),
      ]).toEqual([
        without("failoverSeconds", "lagSeconds"),
        without("lagSeconds"),
        without(),
      ]);
    });
  });
});

describe("specOf", () => {
  describe("入力欄の中身を Spec の単位に直し、入力欄にない項目を元の Spec から写す", () => {
    it("同値分割: 見本の入力欄 → 見本の Spec", () => {
      expect(specOf(draft, webSpec)).toEqual({ kind: "ok", value: webSpec });
    });
    it("デシジョンテーブル: 目標に 99.9 と 99.99、ミリ秒に 33 と書く → 0.999 と 0.9999 と 0.033。割り算の端数を、エンジンに渡さない", () => {
      const spec = specFrom({
        availabilityPercent: "99.9",
        latencyPercent: "99.99",
        latencyMs: "33",
      });
      expect(spec?.slos).toEqual([
        { kind: "availability", objective: 0.999, window: 2_592_000 },
        { kind: "latency", threshold: 0.033, objective: 0.9999 },
      ]);
    });
    it("同値分割: 見本の入力欄 → 項目の並びも見本の Spec と同じ。URL に書く JSON が変わらない", () => {
      const result = specOf(draft, webSpec);
      expect(result.kind === "ok" && JSON.stringify(result.value)).toBe(
        JSON.stringify(webSpec),
      );
    });
    it("同値分割: 処理 25 ms、目標 99.5%、期間 7 日、閾値 250 ms、送信 3 回、冪等なし → 秒、割合、秒、秒、3、false", () => {
      const spec = specFrom({
        processingMs: "25",
        availabilityPercent: "99.5",
        windowDays: "7",
        latencyMs: "250",
        maxAttempts: 3,
        idempotent: false,
      });
      expect(spec?.stage.pool.service).toEqual({
        kind: "exponential",
        mean: 0.025,
      });
      expect(spec?.slos).toEqual([
        { kind: "availability", objective: 0.995, window: 604_800 },
        { kind: "latency", threshold: 0.25, objective: 0.99 },
      ]);
      expect(spec?.stage.delivery.max_attempts).toBe(3);
      expect(spec?.stage.store.idempotent_effect).toBe(false);
    });
    it("デシジョンテーブル: DB が 1 台、同期、非同期 → failover と遅れを、組み方が読む分だけ写す", () => {
      const written = { failoverSeconds: "45", lagSeconds: "2.5" };
      expect(
        (["single", "sync", "async"] as const).map(
          (db) => specFrom({ ...written, db })?.stage.store.nodes,
        ),
      ).toEqual([
        { kind: "single" },
        { kind: "standby", replication: { kind: "sync" }, failover: 45 },
        {
          kind: "standby",
          replication: { kind: "async", lag: 2.5 },
          failover: 45,
        },
      ]);
    });
    it("同値分割: 書き込む時点 → 元の Spec のまま。場面と障害の回数の上限は、入力欄のまま", () => {
      const spec = specFrom({ normal: "10", peak: "20" });
      expect(spec?.scenarios).toEqual(webSpec.scenarios);
      expect(spec?.faults).toEqual(webSpec.faults);
      expect(spec?.stage.delivery.ack).toBe(webSpec.stage.delivery.ack);
      expect(spec?.workload).toEqual({ kind: "open", normal: 10, peak: 20 });
    });
    it("同値分割: 場面を 1 つにして、上限を停止 2 回、DB の障害 0 回にする → その場面と上限の Spec", () => {
      const spec = specFrom({
        scenes: {
          scenes: [
            {
              load: "peak",
              faults: [
                {
                  fault: "processorCrash",
                  when: "at",
                  time: "45",
                  points: "8",
                },
              ],
            },
          ],
          crashes: "2",
          storeFailures: "0",
          estimate: false,
          crashesPerYear: "12",
          storeFailuresPerYear: "1",
          onTimePercent: "99",
          mix: false,
          peakPercent: "10",
        },
      });
      expect(spec?.scenarios).toEqual([
        {
          load: "peak",
          faults: [{ fault: "processorCrash", at: { kind: "at", time: 45 } }],
        },
      ]);
      expect(spec?.faults).toEqual({ processor_crashes: 2, store_failures: 0 });
    });
    it("デシジョンテーブル: 見積もるを入れて年に 24 回と 2 回、切 → 頻度の項目のある Spec、項目のない Spec", () => {
      const rated = specFrom({
        scenes: {
          ...draft.scenes,
          estimate: true,
          crashesPerYear: "24",
          storeFailuresPerYear: "2",
        },
      });
      expect(rated?.faults_per_year).toEqual({
        processor_crashes: 24,
        store_failures: 2,
      });
      expect(Object.keys(specFrom({}) ?? {})).not.toContain("faults_per_year");
    });
    it("同値分割: 頻度のある Spec を開いて、そのまま Spec に戻す → 項目の並びも同じ。URL に書く JSON が変わらない", () => {
      const rated: Spec = {
        ...webSpec,
        faults_per_year: { processor_crashes: 24, store_failures: 2 },
      };
      const opened = draftOf(rated);
      const result =
        opened.kind === "ok" ? specOf(opened.value, rated) : undefined;
      expect(result?.kind === "ok" && JSON.stringify(result.value)).toBe(
        JSON.stringify(rated),
      );
    });
    it("同値分割: 頻度と割合のある Spec を開いて、そのまま Spec に戻す → 項目の並びも同じ。URL に書く JSON が変わらない", () => {
      const mixed: Spec = {
        ...webSpec,
        faults_per_year: { processor_crashes: 24, store_failures: 2 },
        peak_share: 0.0833,
      };
      const opened = draftOf(mixed);
      const result =
        opened.kind === "ok" ? specOf(opened.value, mixed) : undefined;
      expect(result?.kind === "ok" && JSON.stringify(result.value)).toBe(
        JSON.stringify(mixed),
      );
    });
    it("同値分割: 頻度と割合のある Spec を開いて、混ぜるを切にする → 元の Spec の割合を写さず、頻度だけの Spec", () => {
      const rated: Spec = {
        ...webSpec,
        faults_per_year: { processor_crashes: 12, store_failures: 1 },
      };
      const opened = draftOf({ ...rated, peak_share: 0.0833 });
      const result =
        opened.kind === "ok"
          ? specOf(
              {
                ...opened.value,
                scenes: { ...opened.value.scenes, mix: false },
              },
              { ...rated, peak_share: 0.0833 },
            )
          : undefined;
      expect(result?.kind === "ok" && JSON.stringify(result.value)).toBe(
        JSON.stringify(rated),
      );
    });
    it("同値分割: 頻度のある Spec を開いて、見積もるを切にする → 元の Spec の頻度を写さず、項目のない Spec", () => {
      const rated: Spec = {
        ...webSpec,
        faults_per_year: { processor_crashes: 24, store_failures: 2 },
      };
      const result = specOf(
        { ...draft, scenes: { ...draft.scenes, estimate: false } },
        rated,
      );
      expect(result.kind === "ok" && JSON.stringify(result.value)).toBe(
        JSON.stringify(webSpec),
      );
    });
    it("同値分割: 到着率の欄と、場面の上限の欄が読めない → 欄の名前と、場面の中の場所を並べる", () => {
      expect(
        specOf(
          {
            ...draft,
            normal: "",
            scenes: { ...draft.scenes, storeFailures: "" },
          },
          webSpec,
        ),
      ).toEqual({ kind: "err", error: ["normal", "faults.store_failures"] });
    });
    it("同値分割: 場面の上限の欄だけが読めない → 場面の中の場所だけを並べる", () => {
      expect(
        specOf({ ...draft, scenes: { ...draft.scenes, crashes: "" } }, webSpec),
      ).toEqual({ kind: "err", error: ["faults.processor_crashes"] });
    });
    it("デシジョンテーブル: 処理時間 25 ms で、ばらつく、一定 → 平均 0.025 秒の exponential、0.025 秒の fixed", () => {
      const service = (serviceVaries: boolean) =>
        specFrom({ processingMs: "25", serviceVaries })?.stage.pool.service;
      expect(service(true)).toEqual({ kind: "exponential", mean: 0.025 });
      expect(service(false)).toEqual({ kind: "fixed", time: 0.025 });
    });
    it("デシジョンテーブル: response を先に返す、あとに返す → beforeEffect、元の Spec の書き込む時点の afterEffect", () => {
      expect(specFrom({ ackAfterWrite: false })?.stage.delivery.ack).toEqual({
        kind: "beforeEffect",
      });
      expect(specFrom({ ackAfterWrite: true })?.stage.delivery.ack).toEqual({
        kind: "afterEffect",
        effect_at: 0.8,
      });
    });
    it("デシジョンテーブル: 元の Spec が先に返す構成で、あとに返すに切り替える → テンプレートの時点 0.8 で書き込む。元の時点が 0.5 なら 0.5 のまま", () => {
      const withAck = (ack: Spec["stage"]["delivery"]["ack"]): Spec => ({
        ...webSpec,
        stage: {
          ...webSpec.stage,
          delivery: { ...webSpec.stage.delivery, ack },
        },
      });
      const from = (base: Spec) => {
        const result = specOf({ ...draft, ackAfterWrite: true }, base);
        return result.kind === "ok"
          ? result.value.stage.delivery.ack
          : undefined;
      };
      expect(from(withAck({ kind: "beforeEffect" }))).toEqual({
        kind: "afterEffect",
        effect_at: 0.8,
      });
      expect(from(withAck({ kind: "afterEffect", effect_at: 0.5 }))).toEqual({
        kind: "afterEffect",
        effect_at: 0.5,
      });
    });
    test.prop([
      fc.integer({ min: 0, max: 99_999_999 }),
      fc.integer({ min: 0, max: 99_999_999 }),
    ])(
      "性質: 小数点以下 3 桁までの任意の数を書いた欄 → Spec にして入力欄に戻し、もう一度 Spec にしても同じ",
      (thousandths, other) => {
        const first = String(thousandths / 1000);
        const second = String(other / 1000);
        const spec = specFrom({
          normal: first,
          processingMs: second,
          availabilityPercent: first,
          windowDays: second,
          latencyMs: first,
          latencyPercent: second,
          failoverSeconds: first,
        });
        const again = spec === undefined ? undefined : draftOf(spec);
        expect(again?.kind).toBe("ok");
        expect(
          again?.kind === "ok" ? specOf(again.value, webSpec) : undefined,
        ).toEqual({ kind: "ok", value: spec });
      },
    );
  });
  describe("数として読めない欄を、すべて並べて断る", () => {
    it("デシジョンテーブル: 空、空白、文字、無限大になる数 → その 4 つの欄", () => {
      expect(
        specOf(
          {
            ...draft,
            normal: "",
            replicas: "  ",
            processingMs: "abc",
            latencyMs: "1e999",
          },
          webSpec,
        ),
      ).toEqual({
        kind: "err",
        error: ["normal", "replicas", "processingMs", "latencyMs"],
      });
    });
    it("同値分割: 負の数と小数と指数の表記 → 読める。範囲はエンジンが答える", () => {
      expect(
        specFrom({ normal: "-1", replicas: "2.5", peak: "1e3" })?.workload,
      ).toEqual({ kind: "open", normal: -1, peak: 1000 });
    });
    it("デシジョンテーブル: 読めない failover と遅れ → DB が 1 台なら通り、同期なら failover、非同期なら両方を断る", () => {
      const unreadable = { failoverSeconds: "", lagSeconds: "x" };
      expect(
        (["single", "sync", "async"] as const).map((db) => {
          const result = specOf({ ...draft, ...unreadable, db }, webSpec);
          return result.kind === "err" ? result.error : [];
        }),
      ).toEqual([[], ["failoverSeconds"], ["failoverSeconds", "lagSeconds"]]);
    });
  });
});

describe("fieldAt", () => {
  describe("エンジンが返す誤りの場所を、入力欄に結び付ける", () => {
    it("同値分割: 一定の処理時間の場所 → 処理時間の欄", () => {
      expect(fieldAt("stage.pool.service.time")).toBe("processingMs");
    });
    it("デシジョンテーブル: 入力欄のある 13 の場所 → それぞれの欄", () => {
      expect(
        [
          "workload.normal",
          "workload.peak",
          "stage.pool.replicas",
          "stage.pool.concurrency",
          "stage.pool.service.mean",
          "stage.delivery.redelivery.timeout",
          "stage.delivery.max_attempts",
          "stage.store.nodes.failover",
          "stage.store.nodes.replication.lag",
          "slos[0].objective",
          "slos[0].window",
          "slos[1].threshold",
          "slos[1].objective",
        ].map(fieldAt),
      ).toEqual([
        "normal",
        "peak",
        "replicas",
        "concurrency",
        "processingMs",
        "timeoutSeconds",
        "maxAttempts",
        "failoverSeconds",
        "lagSeconds",
        "availabilityPercent",
        "windowDays",
        "latencyMs",
        "latencyPercent",
      ]);
    });
    it("同値分割: 入力欄のない場所と、Object が持つ名前 → undefined", () => {
      expect(
        ["scenarios[2].faults[0].at", "constructor", "toString", ""].map(
          fieldAt,
        ),
      ).toEqual([undefined, undefined, undefined, undefined]);
    });
  });
});

describe("violationText", () => {
  describe("検証の誤りを、範囲の数字を書かずに文にする", () => {
    it("デシジョンテーブル: 13 種類の誤り → それぞれの文", () => {
      expect(
        [
          { kind: "outOfRange" as const, expected: "count" as const },
          { kind: "zero" as const },
          { kind: "peakBelowNormal" as const },
          { kind: "workloadMismatch" as const },
          {
            kind: "faultsExceedBounds" as const,
            fault: "storeFailure" as const,
          },
          { kind: "noScenario" as const },
          { kind: "exceedsShare" as const },
          { kind: "tooManyScenarios" as const },
          { kind: "tooManySweepRuns" as const },
          { kind: "tooMuchWork" as const },
          { kind: "tooManyFaults" as const },
          { kind: "tooManySlos" as const },
          { kind: "unknownField" as const },
        ].map(violationText),
      ).toEqual([
        "受け入れられる範囲の外にある。",
        "0 は書けない。",
        "ピークは、通常の到着率以上にする。",
        "この構成の負荷の形では、意味を持たない。",
        "場面の障害の回数が、検査する障害の回数の上限を超えている。",
        "SLO を測る場面がない。",
        "Worker 1 台の担当分を超えている。",
        "場面が多すぎる。",
        "1 つの場面で、時刻を変えて試す組が多すぎる。",
        "Item の数と届ける回数が多すぎて、ブラウザでは走らせられない。Item を減らすか、届ける回数を減らす。",
        "障害の回数の上限が大きすぎる。",
        "SLO が多すぎる。",
        "知らない項目である。名前の書き間違いでないか確かめる。",
      ]);
    });
  });
});
