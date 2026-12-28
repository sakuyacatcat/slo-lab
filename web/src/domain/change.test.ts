import { describe, expect, it } from "vitest";
import type { Evidence } from "../generated/Evidence";
import type { Finding } from "../generated/Finding";
import type { IncidentAllowance } from "../generated/IncidentAllowance";
import type { Observed } from "../generated/Observed";
import type { SceneVerdict } from "../generated/SceneVerdict";
import type { Verdict } from "../generated/Verdict";
import { changes } from "./change";

const bounds = { processor_crashes: 1, store_failures: 1 };
const holds = (states: number): Evidence => ({
  kind: "checked",
  outcome: { kind: "holds", bounds, states },
});
const incident = (
  allowance: IncidentAllowance,
  verdict: SceneVerdict,
): Evidence => ({
  kind: "simulated",
  scenario: 0,
  observed: { kind: "incident", allowance },
  verdict,
});
const atMost = (times: number): Evidence =>
  incident({ kind: "atMost", times, lost: 100, recovered_after: 40 }, "met");
const finding = (verdict: Verdict, evidence: Evidence[]): Finding => ({
  requirement: { kind: "capacity" },
  verdict,
  evidence,
  assumptions: [],
});

describe("changes", () => {
  describe("所見ごとに、同じ位置の直前の所見からの違いを返す", () => {
    it("同値分割: 判定が満たすから満たさないに変わる → 前と後の判定", () => {
      expect(
        changes([finding("met", [holds(1)])], [finding("notMet", [holds(1)])]),
      ).toEqual([{ kind: "verdict", from: "met", to: "notMet" }]);
    });
    it("デシジョンテーブル: 判定は同じで、場面の答えの種類か場面の判定が変わる → 場面の違い", () => {
      const scene = (observed: Observed, verdict: SceneVerdict): Evidence => ({
        kind: "simulated",
        scenario: 0,
        observed,
        verdict,
      });
      const steady: Observed = { kind: "steady", failed: 0, arrivals: 8 };
      for (const [before, after] of [
        [atMost(5), incident({ kind: "unlimited" }, "met")],
        [scene(steady, "met"), scene(steady, "notJudged")],
        [scene(steady, "met"), scene({ kind: "notMeasured" }, "met")],
      ] as const) {
        expect(
          changes([finding("met", [before])], [finding("met", [after])]),
        ).toEqual([{ kind: "scenes" }]);
      }
    });
    it("デシジョンテーブル: 状態の数、回数、計算した値だけが変わる → 違いなし", () => {
      const computed = (value: number): Evidence => ({
        kind: "computed",
        quantity: { kind: "capacityAfterCrashes" },
        value,
      });
      for (const [before, after] of [
        [holds(828), holds(891)],
        [atMost(5), atMost(4)],
        [computed(300), computed(600)],
      ] as const) {
        expect(
          changes([finding("met", [before])], [finding("met", [after])]),
        ).toEqual([{ kind: "same" }]);
      }
    });
    it("デシジョンテーブル: 判定は同じで、見積もりの種類が変わる、見積もりの数字だけが変わる → 場面の違い、違いなし", () => {
      const expected = (failures: number): Evidence => ({
        kind: "estimated",
        basis: { kind: "load", load: "peak" },
        estimate: {
          kind: "expected",
          failures,
          budget: 500,
          availability: 0.9,
        },
        verdict: "notMet",
      });
      const unbounded: Evidence = {
        kind: "estimated",
        basis: { kind: "load", load: "peak" },
        estimate: { kind: "unbounded" },
        verdict: "notMet",
      };
      expect(
        changes(
          [
            finding("notMet", [expected(600)]),
            finding("notMet", [expected(600)]),
          ],
          [finding("notMet", [unbounded]), finding("notMet", [expected(700)])],
        ),
      ).toEqual([{ kind: "scenes" }, { kind: "same" }]);
    });
    it("境界値: 直前の所見が 1 つ少ない → 増えた所見は違いなし", () => {
      const same = finding("met", [holds(1)]);
      expect(changes([same], [same, finding("notMet", [holds(1)])])).toEqual([
        { kind: "same" },
        { kind: "same" },
      ]);
    });
    it("境界値: 後の所見が 0 件 → 空の列", () => {
      expect(changes([finding("met", [holds(1)])], [])).toEqual([]);
    });
  });
});
