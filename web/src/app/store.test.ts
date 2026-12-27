import { describe, expect, it } from "vitest";
import { webSpec } from "../domain/sample";
import { hashOf } from "../domain/url";
import { type WebDraft, draftOf } from "../domain/webForm";
import type { AssessRequest } from "../generated/AssessRequest";
import type { AssessResponse } from "../generated/AssessResponse";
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

/** エンジンと外の世界の代わり。応答と時計を、テストが手で進める。 */
function harness(hash = "") {
  const assessed: AssessRequest[] = [];
  const answers: ((response: AssessResponse) => void)[] = [];
  const parsed: string[] = [];
  const hashes: string[] = [];
  const timers: (() => void)[] = [];
  let spec: SpecResponse = { kind: "ok", value: webSpec };
  const store = createStore(
    {
      defaultWebSpec: () => Promise.resolve(spec),
      parseSpec: (json) => {
        parsed.push(json);
        return Promise.resolve(spec);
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
    respond: (response: SpecResponse) => {
      spec = response;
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
});
