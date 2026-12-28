import { describe, expect, it } from "vitest";
import type { Evidence } from "../generated/Evidence";
import type { Finding } from "../generated/Finding";
import type { IncidentAllowance } from "../generated/IncidentAllowance";
import type { Unsteady } from "../generated/Unsteady";
import type { Slo } from "../generated/Slo";
import { batchSpec, webSpec } from "./sample";
import {
  actionText,
  assumptionStatus,
  checkedText,
  computedPair,
  estimateLabel,
  estimateText,
  evidenceKinds,
  observedText,
  requirementLabel,
  scenarioLabel,
  summary,
  verdictStatus,
  wordsOf,
} from "./text";

const bounds = { processor_crashes: 1, store_failures: 1 };
const holds: Evidence = {
  kind: "checked",
  outcome: { kind: "holds", bounds, states: 1828 },
};
const capacity: Evidence = {
  kind: "computed",
  quantity: { kind: "capacityAfterCrashes" },
  value: 600,
};
const scene = (
  scenario: number,
  verdict: "met" | "notMet" | "notJudged",
): Evidence => ({
  kind: "simulated",
  scenario,
  observed: { kind: "steady", failed: 0, arrivals: 8 },
  verdict,
});
const finding = (evidence: Evidence[]): Finding => ({
  requirement: { kind: "capacity" },
  verdict: "met",
  evidence,
  assumptions: [],
});

describe("verdictStatus", () => {
  describe("判定を、印の種類と日本語の名前にする", () => {
    it("デシジョンテーブル: 4 通りの判定 → 満たす、満たさない、判定できない、判定に使わない", () => {
      expect(
        (["met", "notMet", "undetermined", "notJudged"] as const).map(
          verdictStatus,
        ),
      ).toEqual([
        { status: "success", label: "満たす" },
        { status: "error", label: "満たさない" },
        { status: "warning", label: "判定できない" },
        { status: "stopped", label: "判定に使わない" },
      ]);
    });
  });
});

describe("requirementLabel", () => {
  describe("要求を、設計の言葉と SLO の数字で呼ぶ", () => {
    it("デシジョンテーブル: 3 つの性質と処理能力 → 設計の表の名前", () => {
      expect(
        (
          [
            "noDuplicateEffect",
            "noLostAckedWork",
            "alwaysCompletable",
            "capacity",
          ] as const
        ).map((kind) => requirementLabel({ kind })),
      ).toEqual([
        "二重書き込み禁止",
        "データ消失なし",
        "受理した仕事を障害で失わない構造",
        "処理能力",
      ]);
    });
    it("デシジョンテーブル: 3 種類の SLO → 目標をパーセント、期間を日、閾値をミリ秒で書く", () => {
      const slos: Slo[] = [
        { kind: "availability", objective: 0.9995, window: 2_592_000 },
        { kind: "latency", threshold: 0.3, objective: 0.99 },
        { kind: "completion", deadline: 21_600 },
      ];
      expect(slos.map((slo) => requirementLabel({ kind: "slo", slo }))).toEqual(
        [
          "Availability 99.95% (30 日)",
          "Latency 300 ms 以内が 99%",
          "Completion 06:00 までに完了",
        ],
      );
    });
  });
});

describe("evidenceKinds", () => {
  describe("根拠の種類を、出てきた順に重複なく並べる", () => {
    it("同値分割: 計算、場面、場面、検査 → 計算、シミュレーション、検査", () => {
      expect(
        evidenceKinds(
          finding([capacity, scene(0, "met"), scene(1, "met"), holds]),
        ),
      ).toEqual(["計算", "シミュレーション", "検査"]);
    });
    it("同値分割: 計算、場面、見積もり、見積もり → 計算、シミュレーション、見積もり", () => {
      const estimated: Evidence = {
        kind: "estimated",
        basis: { kind: "load", load: "peak" },
        estimate: { kind: "unbounded" },
        verdict: "notMet",
      };
      expect(
        evidenceKinds(
          finding([capacity, scene(0, "met"), estimated, estimated]),
        ),
      ).toEqual(["計算", "シミュレーション", "見積もり"]);
    });
  });
});

describe("scenarioLabel", () => {
  describe("場面を、負荷と到着率と障害で説明する", () => {
    it("デシジョンテーブル: 障害なしの通常と、DB の障害のピーク → 到着率と、障害の時刻と種類", () => {
      expect([scenarioLabel(webSpec, 0), scenarioLabel(webSpec, 1)]).toEqual([
        "通常 200 件/秒、障害なし",
        "ピーク 300 件/秒、60 秒に DB の障害",
      ]);
    });
    it("デシジョンテーブル: 全量が始めにある構成の、障害なしと、停止を 8 通りの時刻で試す場面 → 件数と、Worker の停止を試す時刻の数", () => {
      expect([
        scenarioLabel(batchSpec, 0),
        scenarioLabel(batchSpec, 1),
      ]).toEqual([
        "全量 1,000 件、障害なし",
        "全量 1,000 件、Worker 1 台停止を 8 通りの時刻で",
      ]);
    });
    it("境界値: 場面の数と同じ添字 → 番号だけ", () => {
      expect(scenarioLabel(webSpec, 2)).toBe("場面 2");
    });
  });
});

describe("observedText", () => {
  describe("場面の観測を、件数と割合の文にする", () => {
    it("デシジョンテーブル: 測れない、障害なしの失敗、閾値以内 → それぞれの文", () => {
      expect(
        [
          { kind: "notMeasured" as const },
          { kind: "steady" as const, failed: 22_939, arrivals: 107_747 },
          { kind: "within" as const, succeeded: 59_893, arrivals: 59_894 },
        ].map(observedText),
      ).toEqual([
        "測れなかった",
        "107,747 件のうち 22,939 件が失敗 (21.29%)",
        "100% が閾値以内 (59,893 / 59,894 件)",
      ]);
    });
    it("デシジョンテーブル: 長く続くと満たせない 4 通りの理由 → それぞれの文。小さい割合は 0 でない桁を 2 つ見せる", () => {
      const reasons: Unsteady[] = [
        { kind: "overloaded", rate: 800, capacity: 750 },
        { kind: "timesOut", share: 0.06839 },
        { kind: "timesOut", share: 0.000612 },
        { kind: "tips", waits: 99_800.4 },
        { kind: "slow", within: 0.73612 },
      ];
      expect(
        reasons.map((reason) => observedText({ kind: "unsteady", reason })),
      ).toEqual([
        "負荷 800 件/秒が、処理能力 750 件/秒以上。待ち行列が伸び続ける (待ち行列の式)",
        "長く続くと、6.8% が timeout までに終わらない (待ち行列の式)。観測の長さでは見えない",
        "長く続くと、0.061% が timeout までに終わらない (待ち行列の式)。観測の長さでは見えない",
        "待ち時間がいちど timeout を超えると、再送で負荷が処理能力以上になり、回復しない。期間に 99,800 件がそこまで待つ見込み (待ち行列の式)",
        "長く続くと、閾値以内に成功するのは多くても 73.61% (待ち行列の式)。観測の長さでは見えない",
      ]);
    });
    it("デシジョンテーブル: 6 通りの回数の答え → それぞれの文", () => {
      const allowances: IncidentAllowance[] = [
        { kind: "baselineOverBudget", failed: 3, arrivals: 8 },
        { kind: "doesNotRecover", observed_seconds: 600 },
        { kind: "cutShort", observed_seconds: 150 },
        { kind: "faultNotReached", observed_seconds: 600 },
        { kind: "unlimited" },
        { kind: "atMost", times: 22, lost: 11_420, recovered_after: 59 },
      ];
      expect(
        allowances.map((allowance) =>
          observedText({ kind: "incident", allowance }),
        ),
      ).toEqual([
        "障害がなくても 37.5% が失敗し、予算を超える",
        "600 秒観測しても回復しない",
        "150 秒で打ち切った。障害のあと 240 秒を見届けられず、回復したかどうかは分からない",
        "600 秒では障害の時刻に届かなかった",
        "何回でも許容できる (損失 0 件)",
        "期間に 22 回まで (1 回の損失 11,420 件、回復まで 59 秒)",
      ]);
    });
    it("デシジョンテーブル: 3 通りの完了 → 時刻、365 日を過ぎて完了、完了しない", () => {
      expect(
        [
          { kind: "at" as const, time: 12_933.333 },
          { kind: "afterMaxSeconds" as const },
          { kind: "never" as const },
        ].map((completion) =>
          observedText({
            kind: "completion",
            completion,
            worst_fault_times: [],
          }),
        ),
      ).toEqual(["03:35:33 に完了", "365 日を過ぎて完了", "完了しない"]);
    });
    it("境界値: 時刻を変えて試した障害が 0 個、1 個、2 個 → 何も足さない、その時刻、「と」でつないだ時刻", () => {
      const completion = { kind: "at" as const, time: 18_133.333 };
      expect(
        [[], [2495.83], [2495.83, 7200]].map((worst_fault_times) =>
          observedText({ kind: "completion", completion, worst_fault_times }),
        ),
      ).toEqual([
        "05:02:13 に完了",
        "05:02:13 に完了。いちばん遅くなる障害の時刻は 00:41:35 (同じ遅さなら早いほう)",
        "05:02:13 に完了。いちばん遅くなる障害の時刻は 00:41:35 と 02:00 (同じ遅さなら早いほう)",
      ]);
    });
    it("デシジョンテーブル: 重複 0 件と 1,234 件、欠損 2 件 → 件数", () => {
      expect(
        [
          { kind: "duplicates" as const, count: 0 },
          { kind: "duplicates" as const, count: 1234 },
          { kind: "lost" as const, count: 2 },
        ].map(observedText),
      ).toEqual(["重複 0 件", "重複 1,234 件", "欠損 2 件"]);
    });
  });
});

describe("computedPair", () => {
  describe("計算した値を、名前と単位つきの値にする", () => {
    it("デシジョンテーブル: 4 つの量 → 件/秒、分、件、件/秒", () => {
      expect(
        (
          [
            [{ kind: "capacityAfterCrashes" }, 600],
            [{ kind: "errorBudgetSeconds" }, 1295.999_999_999_857_2],
            [{ kind: "errorBudgetItems", load: "normal" }, 259_199.999_999_97],
            [{ kind: "recoveryMargin", load: "peak" }, -150],
          ] as const
        ).map(([quantity, value]) =>
          computedPair({ kind: "computed", quantity, value }),
        ),
      ).toEqual([
        { label: "App が止まったあとの処理能力", value: "600 件/秒" },
        { label: "止まっていてよい時間", value: "21.6 分" },
        { label: "失敗してよい件数 (通常)", value: "259,200 件" },
        { label: "回復の余裕 (ピーク)", value: "-150 件/秒" },
      ]);
    });
  });
});

describe("checkedText", () => {
  describe("検査の結果を、調べた範囲と状態の数か反例の手数で書く", () => {
    it("デシジョンテーブル: 成り立つ、反例、打ち切り → それぞれの文", () => {
      const trace = [
        { kind: "dispatch" as const, item: 0 },
        { kind: "storeFail" as const },
      ];
      expect(
        [
          { kind: "holds" as const, bounds, states: 1828 },
          { kind: "violated" as const, bounds, trace },
          { kind: "limitReached" as const, bounds, states: 100_000 },
        ].map((outcome) => checkedText(outcome, wordsOf(webSpec))),
      ).toEqual([
        "停止 1 回、DB の障害 1 回までの範囲で 1,828 状態をすべて調べた。違反はない。App の番号だけが違う状態は、1 つと数える。",
        "停止 1 回、DB の障害 1 回までの範囲で、2 手の反例がある。",
        "停止 1 回、DB の障害 1 回までの範囲で 100,000 状態まで調べて打ち切った。違反は見つかっていない。App の番号だけが違う状態は、1 つと数える。",
      ]);
    });
    it("同値分割: 全量が始めにある構成で成り立つ検査 → Storage の障害と、Worker の番号と書く", () => {
      expect(
        checkedText(
          { kind: "holds", bounds: batchSpec.faults, states: 5166 },
          wordsOf(batchSpec),
        ),
      ).toBe(
        "停止 1 回、Storage の障害 0 回までの範囲で 5,166 状態をすべて調べた。違反はない。Worker の番号だけが違う状態は、1 つと数える。",
      );
    });
  });
});

describe("actionText", () => {
  const actions = [
    { kind: "dispatch" as const, item: 0 },
    { kind: "giveUp" as const, item: 1 },
    { kind: "start" as const, attempt: 2, processor: 3 },
    { kind: "effect" as const, attempt: 4 },
    { kind: "ack" as const, attempt: 5 },
    { kind: "crash" as const, processor: 6 },
    { kind: "replicate" as const, item: 7 },
    { kind: "storeFail" as const },
    { kind: "storeRecover" as const },
  ];
  describe("反例の 1 手を、その構成の部品の呼び名で書く", () => {
    it("デシジョンテーブル: 到着が続く構成の 9 種類の手 → client、App、DB の動き", () => {
      expect(
        actions.map((action) => actionText(action, wordsOf(webSpec))),
      ).toEqual([
        "request 0 を送信する",
        "client が request 1 をあきらめる",
        "App 3 が送信 2 の処理を始める",
        "送信 4 が DB に書き込む",
        "送信 5 が response を返す",
        "App 6 が止まる",
        "request 7 の書き込みが複製に届く",
        "DB の応答中の node が失われる",
        "残った node が応答を始める",
      ]);
    });
    it("デシジョンテーブル: 全量が始めにある構成の 9 種類の手 → Queue、Worker、Storage の動き", () => {
      expect(
        actions.map((action) => actionText(action, wordsOf(batchSpec))),
      ).toEqual([
        "Item 0 を配信する",
        "Queue が Item 1 をあきらめる",
        "Worker 3 が配信 2 の処理を始める",
        "配信 4 が Storage に書き込む",
        "配信 5 が ack を返す",
        "Worker 6 が止まる",
        "Item 7 の書き込みが複製に届く",
        "Storage の応答中の node が失われる",
        "残った node が応答を始める",
      ]);
    });
  });
});

describe("assumptionStatus", () => {
  describe("仮定と、試した結果を 1 つの文にする", () => {
    it("デシジョンテーブル: 破れなかった、破れた、試していない → 印の種類と文", () => {
      expect(
        [
          {
            kind: "timelyTimeouts" as const,
            tested: { kind: "held" as const },
          },
          {
            kind: "timelyTimeouts" as const,
            tested: { kind: "broken" as const, times: 97_363, scenario: 1 },
          },
          {
            kind: "restoredBetweenIncidents" as const,
            tested: { kind: "notTested" as const },
          },
        ].map((assumption) => assumptionStatus(webSpec, assumption)),
      ).toEqual([
        {
          status: "success",
          label:
            "timeout は、送信が失われたときだけ起きる。走らせた場面では破れなかった。",
        },
        {
          status: "warning",
          label:
            "timeout は、送信が失われたときだけ起きる。「ピーク 300 件/秒、60 秒に DB の障害」で 97,363 回破れた。",
        },
        {
          status: "info",
          label: "障害と障害のあいだに、構成が元に戻る。試していない。",
        },
      ]);
    });
    it("同値分割: 全量が始めにある構成で、timeout の仮定が 24 回破れた → 「配信」と書き、場面も Worker の言葉で書く", () => {
      expect(
        assumptionStatus(batchSpec, {
          kind: "timelyTimeouts",
          tested: { kind: "broken", times: 24, scenario: 1 },
        }),
      ).toEqual({
        status: "warning",
        label:
          "timeout は、配信が失われたときだけ起きる。「全量 1,000 件、Worker 1 台停止を 8 通りの時刻で」で 24 回破れた。",
      });
    });
  });
});

describe("estimateText", () => {
  describe("障害の頻度からの見積もりを、件数と予算の割合と可用性で書く", () => {
    it("同値分割: 6,681.4 件を失う見込みで、予算 388,800 件、可用性 0.9999914 → 件数は整数、割合は小数 1 桁、可用性は小数 4 桁", () => {
      expect(
        estimateText({
          kind: "expected",
          failures: 6681.369863013699,
          budget: 388_800,
          availability: 0.9999914077033655,
        }),
      ).toBe(
        "期間に 6,681 件を失う見込み (予算 388,800 件の 1.7%)。可用性の見込みは 99.9991%",
      );
    });
    it("境界値: 予算が 0 件で、失う見込みが 0 件と 5 件 → 割合は書かず、失敗してよい件数は 0 件と書く", () => {
      const text = (failures: number, availability: number) =>
        estimateText({ kind: "expected", failures, budget: 0, availability });
      expect(text(0, 1)).toBe(
        "期間に 0 件を失う見込み (失敗してよい件数は 0 件)。可用性の見込みは 100%",
      );
      expect(text(5, 0.5)).toBe(
        "期間に 5 件を失う見込み (失敗してよい件数は 0 件)。可用性の見込みは 50%",
      );
    });
    it("同値分割: 見込みが予算の 1.5 倍 → 150% と書く", () => {
      expect(
        estimateText({
          kind: "expected",
          failures: 750,
          budget: 500,
          availability: 0.625,
        }),
      ).toBe(
        "期間に 750 件を失う見込み (予算 500 件の 150%)。可用性の見込みは 62.5%",
      );
    });
    it("デシジョンテーブル: 上限がない、分からない → それぞれの理由", () => {
      expect(estimateText({ kind: "unbounded" })).toBe(
        "障害のない場面か、頻度を入れた障害のあとで、失敗が収まらない。見込みの失敗に上限がない",
      );
      expect(estimateText({ kind: "unknown" })).toBe(
        "頻度を入れた障害について、1 回の影響が分からない。その障害だけを起こす場面と、障害のない場面が要る",
      );
    });
    it("同値分割: 間に合う確率 0.99576、目標 0.99、障害の見込み 0.004228 回 → 確率は小数 2 桁、見込みは小数 4 桁", () => {
      expect(
        estimateText({
          kind: "onTime",
          on_time: 0.9957630898607633,
          objective: 0.99,
          faults: 0.0042279722645019455,
        }),
      ).toBe(
        "期限に間に合う確率は 99.58% 以上 (目標 99%)。実行のあいだに障害が起きる見込みは 0.0042 回。2 回以上起きる実行は、間に合わないものとして数える",
      );
    });
  });
});

describe("estimateLabel", () => {
  describe("見積もりの前提にした負荷を、到着率つきで書く", () => {
    it("デシジョンテーブル: 見本の Web の構成の通常、ピーク → 200 件/秒、300 件/秒が続くとして", () => {
      expect([
        estimateLabel(webSpec, { kind: "load", load: "normal" }),
        estimateLabel(webSpec, { kind: "load", load: "peak" }),
      ]).toEqual([
        "通常 200 件/秒が続くとして",
        "ピーク 300 件/秒が続くとして",
      ]);
    });
    it("同値分割: 見本の batch の構成の全量 → 1,000 件の実行 1 回", () => {
      expect(estimateLabel(batchSpec, { kind: "load", load: "backlog" })).toBe(
        "全量 1,000 件の実行 1 回",
      );
    });
    it("デシジョンテーブル: 通常とピークを混ぜて、ピークが時間の 10%、8.33% → 割合と、両方の到着率を書く", () => {
      expect([
        estimateLabel(webSpec, { kind: "mixed", peak_share: 0.1 }),
        estimateLabel(webSpec, { kind: "mixed", peak_share: 0.0833 }),
      ]).toEqual([
        "時間の 10% がピーク 300 件/秒、残りが通常 200 件/秒として",
        "時間の 8.33% がピーク 300 件/秒、残りが通常 200 件/秒として",
      ]);
    });
  });
});

describe("summary", () => {
  describe("所見の根拠を、一覧の 1 行に収まる文にする", () => {
    it("デシジョンテーブル: 成り立つ検査、反例、計算 → 状態の数、反例の手数、値", () => {
      const violated: Evidence = {
        kind: "checked",
        outcome: {
          kind: "violated",
          bounds,
          trace: [{ kind: "storeFail" }, { kind: "storeRecover" }],
        },
      };
      expect(
        [[holds], [violated], [capacity]].map((evidence) =>
          summary(finding(evidence)),
        ),
      ).toEqual(["検査: 1,828 状態", "検査: 2 手の反例", "計算: 600 件/秒"]);
    });
    it("同値分割: 計算と、満たす、満たさない、判定に使わないの 3 場面 → 場面の数と、満たさない場面の数", () => {
      expect(
        summary(
          finding([
            capacity,
            scene(0, "met"),
            scene(1, "notMet"),
            scene(2, "notJudged"),
          ]),
        ),
      ).toBe("計算、シミュレーション: 3 場面のうち 1 場面が満たさない");
    });
    it("同値分割: 成り立つ検査に、判定に使わない 2 場面が続く → 検査の状態の数を書き、場面は種類にだけ出る", () => {
      expect(
        summary(finding([holds, scene(0, "notJudged"), scene(1, "notJudged")])),
      ).toBe("検査、シミュレーション: 1,828 状態");
    });
    it("デシジョンテーブル: 場面のあとに見積もりが続き、予算に入る、超える、出せない → 場面の数のあとに、見積もりの結果を添える", () => {
      const estimated = (
        load: "normal" | "peak",
        verdict: "met" | "notMet" | "undetermined",
      ): Evidence => ({
        kind: "estimated",
        basis: { kind: "load", load },
        estimate: { kind: "unknown" },
        verdict,
      });
      const line = (...estimates: Evidence[]) =>
        summary(finding([capacity, scene(0, "met"), ...estimates]));
      expect([
        line(estimated("normal", "met"), estimated("peak", "met")),
        line(estimated("normal", "met"), estimated("peak", "notMet")),
        line(estimated("normal", "undetermined"), estimated("peak", "met")),
        line(estimated("normal", "undetermined"), estimated("peak", "notMet")),
      ]).toEqual([
        "計算、シミュレーション、見積もり: 1 場面のうち 0 場面が満たさない、見積もりは予算に入る",
        "計算、シミュレーション、見積もり: 1 場面のうち 0 場面が満たさない、見積もりは予算を超える",
        "計算、シミュレーション、見積もり: 1 場面のうち 0 場面が満たさない、見積もりは出せない",
        "計算、シミュレーション、見積もり: 1 場面のうち 0 場面が満たさない、見積もりは予算を超える",
      ]);
    });
    it("デシジョンテーブル: 間に合う確率の見積もりが目標を満たす、届かない → 予算ではなく、目標の言葉で添える", () => {
      const onTime = (verdict: "met" | "notMet"): Evidence => ({
        kind: "estimated",
        basis: { kind: "load", load: "backlog" },
        estimate: {
          kind: "onTime",
          on_time: 0.99,
          objective: 0.9,
          faults: 0.1,
        },
        verdict,
      });
      const line = (verdict: "met" | "notMet") =>
        summary(
          finding([scene(0, "met"), scene(1, "notJudged"), onTime(verdict)]),
        );
      expect([line("met"), line("notMet")]).toEqual([
        "シミュレーション、見積もり: 2 場面のうち 0 場面が満たさない、見積もりは目標を満たす",
        "シミュレーション、見積もり: 2 場面のうち 0 場面が満たさない、見積もりは目標に届かない",
      ]);
    });
    it("境界値: 根拠が 0 件 → 空の文字列", () => {
      expect(summary(finding([]))).toBe("");
    });
  });
});
