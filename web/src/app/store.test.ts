import { describe, expect, it } from "vitest";
import { type BatchDraft, batchDraftOf } from "../domain/batchForm";
import { batchInput, batchSpec, webSpec } from "../domain/sample";
import {
  baseHashOf,
  batchBaseHashOf,
  batchHashOf,
  hashOf,
} from "../domain/url";
import { type WebDraft, draftOf, specOf } from "../domain/webForm";
import type { AssessRequest } from "../generated/AssessRequest";
import type { AssessResponse } from "../generated/AssessResponse";
import type { BatchInput } from "../generated/BatchInput";
import type { BatchResponse } from "../generated/BatchResponse";
import type { Finding } from "../generated/Finding";
import type { SpecResponse } from "../generated/SpecResponse";
import type { Verdict } from "../generated/Verdict";
import { createStore } from "./store";

const finding = (verdict: Verdict): Finding => ({
  requirement: { kind: "capacity" },
  verdict,
  evidence: [],
  assumptions: [],
});

const ok = (verdict: Verdict): AssessResponse => ({
  kind: "ok",
  value: [finding(verdict)],
});

/** `input` を読んで、見本の構成を作ったという答え。 */
const builtFrom = (input: BatchInput): BatchResponse => ({
  kind: "ok",
  value: { input, spec: batchSpec },
});

/** エンジンと外の世界の代わり。応答と時計を、テストが手で進める。 */
function harness(hash = "") {
  const assessed: AssessRequest[] = [];
  const answers: ((response: AssessResponse) => void)[] = [];
  const parsed: string[] = [];
  const hashes: string[] = [];
  const timers: (() => void)[] = [];
  let spec: SpecResponse = { kind: "ok", value: webSpec };
  /** batchSpec に渡された文字列。 */
  const built: string[] = [];
  /** batchSpec の答え。渡された文字列は読まない。 */
  let batch = builtFrom(batchInput);
  const store = createStore(
    {
      defaultWebSpec: () => Promise.resolve(spec),
      parseSpec: (json) => {
        parsed.push(json);
        return Promise.resolve(spec);
      },
      defaultBatchSpec: () =>
        Promise.resolve({
          kind: "ok",
          value: { input: batchInput, spec: batchSpec },
        }),
      batchSpec: (json) => {
        built.push(json);
        return Promise.resolve(batch);
      },
      assess: (request) => {
        assessed.push(request);
        return new Promise((resolve) => {
          answers.push(resolve);
        });
      },
    },
    {
      hash: () => hash,
      replaceHash: (next) => {
        hashes.push(next);
      },
      later: (run) => {
        timers.push(run);
        return () => {
          timers.splice(timers.indexOf(run), 1);
        };
      },
    },
  );
  /** 待っている応答と、その続きの処理を済ませる。 */
  const flush = async () => {
    for (let turn = 0; turn < 5; turn++) {
      await Promise.resolve();
    }
  };
  return {
    store,
    assessed,
    parsed,
    hashes,
    timers,
    flush,
    built,
    respond: (response: SpecResponse) => {
      spec = response;
    },
    respondBatch: (response: BatchResponse) => {
      batch = response;
    },
    /** `index` 番目の assess に答える。 */
    answer: async (index: number, response: AssessResponse) => {
      await flush();
      answers[index]?.(response);
      await flush();
    },
    /** 入力が止まったことにする。 */
    settle: async () => {
      for (const run of timers.splice(0)) {
        run();
      }
      await flush();
    },
  };
}

function draft(changed: Partial<WebDraft>): WebDraft {
  const result = draftOf(webSpec);
  if (result.kind === "err") {
    expect.unreachable("見本は Web テンプレートの形");
  }
  return { ...result.value, ...changed };
}

function batchDraft(changed: Partial<BatchDraft>): BatchDraft {
  return { ...batchDraftOf(batchInput), ...changed };
}

describe("createStore", () => {
  describe("URL に構成があればそれを、なければ既定の構成を開いて、所見を求める", () => {
    it("同値分割: 構成のない URL → 既定の構成を入力欄にして、seed 1 で assess を呼ぶ", async () => {
      const { store, assessed, parsed, flush } = harness("#other=1");
      store.start();
      await flush();
      expect(parsed).toEqual([]);
      expect(assessed).toEqual([{ spec: webSpec, seed: 1 }]);
      expect(store.view()).toMatchObject({
        base: webSpec,
        spec: webSpec,
        draft: draft({}),
        busy: true,
      });
    });
    it("同値分割: 構成のある URL → その文字列をエンジンに読ませる", async () => {
      const { store, parsed, flush } = harness("#spec=%7B%22x%22%3A1%7D");
      store.start();
      await flush();
      expect(parsed).toEqual(['{"x":1}']);
    });
    it("同値分割: エンジンが URL の構成を断る → 誤りを覚え、assess を呼ばず、待たない", async () => {
      const { store, assessed, respond, flush } = harness("#spec=x");
      respond({ kind: "err", error: { kind: "invalidJson" } });
      store.start();
      await flush();
      expect(assessed).toEqual([]);
      expect(store.view()).toMatchObject({
        unreadableUrl: { kind: "invalidJson" },
        busy: false,
        base: undefined,
      });
    });
    it("同値分割: Web テンプレートの形でない構成 → 入力欄を作らず、所見は求める", async () => {
      const batch = {
        ...webSpec,
        workload: { kind: "backlog" as const, items: 3, start: 0 },
      };
      const { store, assessed, respond, flush } = harness();
      respond({ kind: "ok", value: batch });
      store.start();
      await flush();
      expect(store.view().draft).toBeUndefined();
      expect(assessed).toEqual([{ spec: batch, seed: 1 }]);
    });
  });

  describe("所見が届いたら、URL を書き換え、直前の所見との違いを出す", () => {
    it("状態遷移: 満たすの所見のあとに、満たさないの所見が届く → 2 つの構成の URL と、判定の違い", async () => {
      const { store, hashes, assessed, answer, settle } = harness();
      store.start();
      await answer(0, ok("met"));
      expect(store.view()).toMatchObject({
        busy: false,
        assessed: { spec: webSpec, findings: [finding("met")] },
        changes: [{ kind: "same" }],
      });
      store.edit(draft({ idempotent: false }));
      await settle();
      await answer(1, ok("notMet"));
      const edited = assessed[1]?.spec;
      expect(edited?.stage.store.idempotent_effect).toBe(false);
      expect(hashes).toEqual([hashOf(webSpec), hashOf(edited ?? webSpec)]);
      expect(store.view().changes).toEqual([
        { kind: "verdict", from: "met", to: "notMet" },
      ]);
    });
  });

  describe("入力が止まってから、最後の入力だけをエンジンに渡す", () => {
    it("状態遷移: 続けて 2 回書き換える → 入力が止まるまで呼ばず、止まったら 2 回目の構成で 1 回だけ呼ぶ", async () => {
      const { store, assessed, timers, answer, settle } = harness();
      store.start();
      await answer(0, ok("met"));
      store.edit(draft({ replicas: "3" }));
      store.edit(draft({ replicas: "4" }));
      expect(assessed).toHaveLength(1);
      expect(timers).toHaveLength(1);
      expect(store.view().spec?.stage.pool.replicas).toBe(4);
      await settle();
      expect(assessed).toHaveLength(2);
      expect(assessed[1]?.spec.stage.pool.replicas).toBe(4);
    });
    it("状態遷移: 先に呼んだ assess の応答が、あとから届く → 捨てて、最後の入力の応答だけを出す", async () => {
      const { store, hashes, answer, settle, flush } = harness();
      store.start();
      await flush();
      store.edit(draft({ replicas: "3" }));
      await settle();
      await answer(1, ok("notMet"));
      await answer(0, ok("met"));
      expect(store.view().assessed?.findings).toEqual([finding("notMet")]);
      expect(hashes).toHaveLength(1);
      expect(store.view().busy).toBe(false);
    });
  });

  describe("読めない入力と検証で断られた入力では、前の所見を残す", () => {
    it("状態遷移: 数でない欄を書く → エンジンを呼ばず、その欄を覚え、構成図の構成と所見は前のまま", async () => {
      const { store, assessed, timers, answer } = harness();
      store.start();
      await answer(0, ok("met"));
      store.edit(draft({ replicas: "3" }));
      store.edit(draft({ replicas: "" }));
      expect(timers).toEqual([]);
      expect(assessed).toHaveLength(1);
      expect(store.view()).toMatchObject({
        unreadable: ["replicas"],
        busy: false,
        assessed: { findings: [finding("met")] },
      });
      expect(store.view().spec?.stage.pool.replicas).toBe(3);
      expect(store.view().draft?.replicas).toBe("");
    });
    it("状態遷移: 読めない欄を書くまえに呼んだ assess の応答が届く → 捨てる", async () => {
      const { store, answer, settle } = harness();
      store.start();
      await answer(0, ok("met"));
      store.edit(draft({ replicas: "3" }));
      await settle();
      store.edit(draft({ replicas: "x" }));
      await answer(1, ok("notMet"));
      expect(store.view().assessed?.findings).toEqual([finding("met")]);
    });
    it("状態遷移: エンジンが検証で断る → 誤りを覚え、URL と所見は前のまま。直すと誤りが消える", async () => {
      const { store, hashes, answer, settle } = harness();
      const errors = [
        { path: "stage.pool.replicas", violation: { kind: "zero" as const } },
      ];
      store.start();
      await answer(0, ok("met"));
      store.edit(draft({ replicas: "0" }));
      await settle();
      await answer(1, { kind: "err", error: { kind: "invalid", errors } });
      expect(store.view()).toMatchObject({
        errors,
        busy: false,
        crashed: false,
        assessed: { findings: [finding("met")] },
      });
      expect(hashes).toHaveLength(1);
      store.edit(draft({ replicas: "5" }));
      await settle();
      await answer(2, ok("met"));
      expect(store.view().errors).toEqual([]);
    });
  });

  describe("既定の構成に戻す", () => {
    it("状態遷移: 読めない URL のあとで reset → 既定の構成を開き、URL の誤りを消す", async () => {
      const { store, assessed, respond, flush } = harness("#spec=x");
      respond({ kind: "err", error: { kind: "wrongShape" } });
      store.start();
      await flush();
      respond({ kind: "ok", value: webSpec });
      store.reset();
      await flush();
      expect(store.view()).toMatchObject({
        unreadableUrl: undefined,
        base: webSpec,
        draft: draft({}),
      });
      expect(assessed).toEqual([{ spec: webSpec, seed: 1 }]);
    });
    it("状態遷移: 入力が止まるのを待っているあいだに reset → 待っていた入力を捨てる", async () => {
      const { store, assessed, timers, answer, flush } = harness();
      store.start();
      await answer(0, ok("met"));
      store.edit(draft({ replicas: "3" }));
      store.reset();
      await flush();
      expect(timers).toEqual([]);
      expect(assessed.map(({ spec }) => spec.stage.pool.replicas)).toEqual([
        5, 5,
      ]);
    });
  });

  describe("変わったことを、聞いている相手に知らせる", () => {
    it("状態遷移: subscribe して書き換え、やめてから書き換える → やめるまでの分だけ呼ばれる", async () => {
      const { store, answer } = harness();
      let calls = 0;
      const unsubscribe = store.subscribe(() => {
        calls++;
      });
      store.start();
      await answer(0, ok("met"));
      const before = calls;
      expect(before).toBeGreaterThan(0);
      unsubscribe();
      store.edit(draft({ replicas: "3" }));
      expect(calls).toBe(before);
    });
  });

  describe("エンジンの呼び出しが失敗したら、止まったと知らせる", () => {
    it("同値分割: assess が JSON でない、形が違うと答える → 送った構成が壊れているので、止まったことにする", async () => {
      const { store, answer } = harness();
      store.start();
      await answer(0, { kind: "err", error: { kind: "wrongShape" } });
      expect(store.view()).toMatchObject({ crashed: true, busy: false });
    });
    it("同値分割: defaultWebSpec が拒否される → 止まったことにして、待たない", async () => {
      const store = createStore(
        {
          defaultWebSpec: () => Promise.reject(new Error("worker")),
          parseSpec: () => Promise.reject(new Error("worker")),
          defaultBatchSpec: () => Promise.reject(new Error("worker")),
          batchSpec: () => Promise.reject(new Error("worker")),
          assess: () => Promise.reject(new Error("worker")),
        },
        { hash: () => "", replaceHash: () => {}, later: () => () => {} },
      );
      store.start();
      for (let turn = 0; turn < 5; turn++) {
        await Promise.resolve();
      }
      expect(store.view()).toMatchObject({ crashed: true, busy: false });
    });
  });

  describe("batch テンプレートは、入力を URL に置き、入力から作った構成の所見を求める", () => {
    it("同値分割: batch の入力のある URL → その文字列をエンジンに読ませ、入力欄と構成を開き、所見が出たら同じ入力を URL に書く", async () => {
      const text = JSON.stringify(batchInput);
      const { store, built, parsed, assessed, hashes, answer, flush } = harness(
        batchHashOf(batchInput),
      );
      store.start();
      await flush();
      expect(built).toEqual([text]);
      expect(parsed).toEqual([]);
      expect(store.view()).toMatchObject({
        spec: batchSpec,
        draft: undefined,
        batch: { draft: batchDraftOf(batchInput), unreadable: [] },
      });
      expect(assessed).toEqual([{ spec: batchSpec, seed: 1 }]);
      await answer(0, ok("met"));
      expect(hashes).toEqual([batchHashOf(batchInput)]);
    });
    it("同値分割: エンジンが URL の入力を断る → 誤りを覚え、入力欄を作らず、assess を呼ばない", async () => {
      const { store, assessed, respondBatch, flush } = harness("#batch=%7B");
      respondBatch({ kind: "err", error: { kind: "invalidJson" } });
      store.start();
      await flush();
      expect(store.view()).toMatchObject({
        batch: undefined,
        unreadableUrl: { kind: "invalidJson" },
        busy: false,
      });
      expect(assessed).toEqual([]);
    });
    it("状態遷移: Web を開いたあとで batch を選び、Web を選び直す → batch の既定の入力欄になり、選び直すと Web の入力欄に戻る", async () => {
      const { store, answer, flush } = harness();
      store.start();
      await answer(0, ok("met"));
      store.choose("batch");
      await flush();
      expect(store.view()).toMatchObject({
        spec: batchSpec,
        draft: undefined,
        batch: { draft: batchDraftOf(batchInput) },
      });
      store.choose("web");
      await flush();
      expect(store.view()).toMatchObject({ spec: webSpec, batch: undefined });
      expect(store.view().draft).toEqual(draft({}));
    });
    it("状態遷移: checkpoint を外す → 入力が止まってから、間隔が null の入力で構成を作り、その構成の所見を求め、その入力を URL に書く", async () => {
      const {
        store,
        built,
        assessed,
        hashes,
        respondBatch,
        answer,
        settle,
        flush,
      } = harness();
      store.choose("batch");
      await answer(0, ok("met"));
      const input = { ...batchInput, checkpoint_interval: null };
      respondBatch(builtFrom(input));
      const edited = batchDraft({ checkpoint: false });
      store.editBatch(edited);
      await flush();
      expect(built).toEqual([]);
      expect(store.view().batch).toEqual({ draft: edited, unreadable: [] });
      await settle();
      expect(built).toEqual([JSON.stringify(input)]);
      expect(assessed).toHaveLength(2);
      await answer(1, ok("notMet"));
      expect(hashes).toEqual([batchHashOf(batchInput), batchHashOf(input)]);
      expect(store.view().changes).toEqual([
        { kind: "verdict", from: "met", to: "notMet" },
      ]);
    });
    it("状態遷移: 時刻でない文字を期限に書く → エンジンを呼ばず、その欄を覚え、所見は前のまま", async () => {
      const { store, built, answer, settle } = harness();
      store.choose("batch");
      await answer(0, ok("met"));
      store.editBatch(batchDraft({ deadline: "6 時" }));
      await settle();
      expect(built).toEqual([]);
      expect(store.view()).toMatchObject({
        batch: { unreadable: ["deadline"] },
        busy: false,
        assessed: { spec: batchSpec },
      });
    });
    it("状態遷移: エンジンが入力を検証で断る → 誤りを覚え、assess を呼ばず、URL と所見は前のまま。直すと誤りが消える", async () => {
      const { store, assessed, hashes, respondBatch, answer, settle } =
        harness();
      store.choose("batch");
      await answer(0, ok("met"));
      const errors = [
        { path: "workers", violation: { kind: "zero" as const } },
      ];
      respondBatch({ kind: "err", error: { kind: "invalid", errors } });
      store.editBatch(batchDraft({ workers: "0" }));
      await settle();
      expect(store.view()).toMatchObject({ errors, busy: false });
      expect(assessed).toHaveLength(1);
      expect(hashes).toEqual([batchHashOf(batchInput)]);
      respondBatch(builtFrom({ ...batchInput, workers: 4 }));
      store.editBatch(batchDraft({ workers: "4" }));
      await settle();
      await answer(1, ok("met"));
      expect(store.view().errors).toEqual([]);
    });
    it("状態遷移: 先の入力の所見が、あとの入力の所見より遅れて届く → 捨てて、あとの入力の所見だけを出す", async () => {
      const { store, built, assessed, answer, settle } = harness();
      store.choose("batch");
      await answer(0, ok("met"));
      store.editBatch(batchDraft({ workers: "4" }));
      await settle();
      store.editBatch(batchDraft({ workers: "5" }));
      await settle();
      expect(built).toHaveLength(2);
      expect(assessed).toHaveLength(3);
      await answer(2, ok("notMet"));
      await answer(1, ok("undetermined"));
      expect(store.view().assessed?.findings[0]?.verdict).toBe("notMet");
      expect(store.view().busy).toBe(false);
    });
    it("状態遷移: Web の所見が出たあとで batch を選ぶ → 前の構成の所見を消し、batch の所見には違いの印を付けない", async () => {
      const { store, answer, flush } = harness();
      store.start();
      await answer(0, ok("met"));
      store.choose("batch");
      await flush();
      expect(store.view().assessed).toBeUndefined();
      await answer(1, ok("notMet"));
      expect(store.view().changes).toEqual([{ kind: "same" }]);
    });
    it("状態遷移: batch を開いているときに reset → batch の既定の入力欄に戻る", async () => {
      const { store, answer, settle, flush } = harness();
      store.choose("batch");
      await answer(0, ok("met"));
      store.editBatch(batchDraft({ workers: "9" }));
      await settle();
      store.reset();
      await flush();
      expect(store.view().batch?.draft).toEqual(batchDraftOf(batchInput));
    });
    it("同値分割: Web を開いているときに editBatch を呼ぶ → 何もしない", async () => {
      const { store, built, answer, settle } = harness();
      store.start();
      await answer(0, ok("met"));
      store.editBatch(batchDraft({}));
      await settle();
      expect(built).toEqual([]);
      expect(store.view().batch).toBeUndefined();
    });
  });

  describe("いまの構成を基準にすると、そのあとの所見を基準と比べる", () => {
    const three = (spec = webSpec) => {
      const result = specOf(draft({ maxAttempts: 3 }), spec);
      if (result.kind === "err") {
        expect.unreachable("読める入力欄");
      }
      return result.value;
    };

    it("状態遷移: 所見が出てから pin → その構成と所見と入力欄が基準になり、違いはなく、URL に基準が入る", async () => {
      const { store, hashes, answer } = harness();
      store.start();
      await answer(0, ok("met"));
      store.pin();
      expect(store.view().baseline).toEqual({
        spec: webSpec,
        findings: [finding("met")],
        form: { kind: "web", draft: draft({}) },
      });
      expect(store.view().changes).toEqual([{ kind: "same" }]);
      expect(hashes.at(-1)).toBe(`${hashOf(webSpec)}${baseHashOf(webSpec)}`);
    });

    it("状態遷移: pin のあと 2 回書き換える → 2 回とも、直前ではなく基準と比べる。URL の基準は変わらない", async () => {
      const { store, hashes, answer, settle } = harness();
      store.start();
      await answer(0, ok("met"));
      store.pin();
      store.edit(draft({ maxAttempts: 3 }));
      await settle();
      await answer(1, ok("notMet"));
      expect(store.view().changes).toEqual([
        { kind: "verdict", from: "met", to: "notMet" },
      ]);
      expect(hashes.at(-1)).toBe(`${hashOf(three())}${baseHashOf(webSpec)}`);
      // 直前は「満たさない」だった。基準は「満たす」なので、違いはない。
      store.edit(draft({ maxAttempts: 4 }));
      await settle();
      await answer(2, ok("met"));
      expect(store.view().changes).toEqual([{ kind: "same" }]);
      expect(store.view().baseline?.spec).toEqual(webSpec);
    });

    it("状態遷移: 書き換えた構成でもう一度 pin → 基準がその構成に替わる", async () => {
      const { store, hashes, answer, settle } = harness();
      store.start();
      await answer(0, ok("met"));
      store.pin();
      store.edit(draft({ maxAttempts: 3 }));
      await settle();
      await answer(1, ok("notMet"));
      store.pin();
      expect(store.view().baseline).toMatchObject({
        spec: three(),
        findings: [finding("notMet")],
        form: { kind: "web", draft: draft({ maxAttempts: 3 }) },
      });
      expect(store.view().changes).toEqual([{ kind: "same" }]);
      expect(hashes.at(-1)).toBe(`${hashOf(three())}${baseHashOf(three())}`);
    });

    it("状態遷移: unpin → 基準と違いの印が消え、URL から基準が消える。次の所見は直前と比べる", async () => {
      const { store, hashes, answer, settle } = harness();
      store.start();
      await answer(0, ok("met"));
      store.pin();
      store.unpin();
      expect(store.view()).toMatchObject({ baseline: undefined, changes: [] });
      expect(hashes.at(-1)).toBe(hashOf(webSpec));
      store.edit(draft({ maxAttempts: 3 }));
      await settle();
      await answer(1, ok("notMet"));
      expect(store.view().changes).toEqual([
        { kind: "verdict", from: "met", to: "notMet" },
      ]);
    });

    it("同値分割: 所見が出る前に pin → 何もしない", async () => {
      const { store, hashes, flush } = harness();
      store.start();
      await flush();
      store.pin();
      expect(store.view().baseline).toBeUndefined();
      expect(hashes).toEqual([]);
    });

    it("デシジョンテーブル: 基準があるときに reset と choose → reset は基準を残し、choose は外す", async () => {
      const { store, answer, flush } = harness();
      store.start();
      await answer(0, ok("met"));
      store.pin();
      store.reset();
      await answer(1, ok("notMet"));
      expect(store.view().baseline?.spec).toEqual(webSpec);
      expect(store.view().changes).toEqual([
        { kind: "verdict", from: "met", to: "notMet" },
      ]);
      store.choose("batch");
      await flush();
      expect(store.view().baseline).toBeUndefined();
    });

    it("状態遷移: batch で pin してから checkpoint を外す → 基準は入力欄ごと残り、URL の basebatch に基準の入力が入る", async () => {
      const { store, hashes, respondBatch, answer, settle } = harness();
      store.choose("batch");
      await answer(0, ok("met"));
      store.pin();
      expect(store.view().baseline?.form).toEqual({
        kind: "batch",
        draft: batchDraftOf(batchInput),
      });
      const input = { ...batchInput, checkpoint_interval: null };
      respondBatch(builtFrom(input));
      store.editBatch(batchDraft({ checkpoint: false }));
      await settle();
      await answer(1, ok("notMet"));
      expect(hashes.at(-1)).toBe(
        `${batchHashOf(input)}${batchBaseHashOf(batchInput)}`,
      );
      expect(store.view().changes).toEqual([
        { kind: "verdict", from: "met", to: "notMet" },
      ]);
    });
  });

  describe("URL に基準があれば、その所見も求めて、基準にする", () => {
    it("同値分割: 構成と基準のある URL → 2 つとも読み、2 つとも所見を求め、基準との違いを出して、同じ URL を書く", async () => {
      const url = `${hashOf(webSpec)}${baseHashOf(webSpec)}`;
      const { store, parsed, assessed, hashes, answer } = harness(url);
      store.start();
      await answer(0, ok("notMet"));
      expect(store.view().baseline).toBeUndefined();
      await answer(1, ok("met"));
      expect(parsed).toEqual([
        JSON.stringify(webSpec),
        JSON.stringify(webSpec),
      ]);
      expect(assessed).toHaveLength(2);
      expect(store.view().baseline).toEqual({
        spec: webSpec,
        findings: [finding("met")],
        form: { kind: "web", draft: draft({}) },
      });
      expect(store.view().changes).toEqual([
        { kind: "verdict", from: "met", to: "notMet" },
      ]);
      expect(hashes.at(-1)).toBe(url);
    });

    it("同値分割: batch の入力と基準のある URL → 2 つとも batchSpec に読ませ、基準は入力欄を持つ", async () => {
      const url = `${batchHashOf(batchInput)}${batchBaseHashOf(batchInput)}`;
      const { store, built, parsed, hashes, answer } = harness(url);
      store.start();
      await answer(0, ok("met"));
      await answer(1, ok("met"));
      expect(built).toEqual([
        JSON.stringify(batchInput),
        JSON.stringify(batchInput),
      ]);
      expect(parsed).toEqual([]);
      expect(store.view().baseline?.form).toEqual({
        kind: "batch",
        draft: batchDraftOf(batchInput),
      });
      expect(hashes.at(-1)).toBe(url);
    });

    it("デシジョンテーブル: 構成のない URL に基準だけがある、batch の URL に Web の基準がある → どちらも基準を読まない", async () => {
      for (const url of [
        `#${baseHashOf(webSpec).slice(1)}`,
        `${batchHashOf(batchInput)}${baseHashOf(webSpec)}`,
      ]) {
        const { store, parsed, assessed, answer } = harness(url);
        store.start();
        await answer(0, ok("met"));
        expect(parsed).toEqual([]);
        expect(assessed).toHaveLength(1);
        expect(store.view()).toMatchObject({
          baseline: undefined,
          unreadableBaseline: false,
        });
      }
    });

    it("同値分割: エンジンが基準の所見を断る → 基準なしで開き、読めなかったと覚える。pin すると消える", async () => {
      const url = `${hashOf(webSpec)}${baseHashOf(webSpec)}`;
      const { store, answer } = harness(url);
      store.start();
      await answer(0, ok("met"));
      await answer(1, { kind: "err", error: { kind: "wrongShape" } });
      expect(store.view()).toMatchObject({
        baseline: undefined,
        unreadableBaseline: true,
        crashed: false,
      });
      store.pin();
      expect(store.view().unreadableBaseline).toBe(false);
    });
  });
});
