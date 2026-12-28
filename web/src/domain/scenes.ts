import type { Fault } from "../generated/Fault";
import type { FaultBounds } from "../generated/FaultBounds";
import type { FaultsPerYear } from "../generated/FaultsPerYear";
import type { Load } from "../generated/Load";
import type { Scenario } from "../generated/Scenario";
import type { TimedFault } from "../generated/TimedFault";
import { decimal } from "./number";
import type { Result } from "./result";

/** 障害を起こす時刻の決め方。決めた時刻に起こすか、時刻を変えて何通りか試す。 */
export type When = "at" | "sweep";

/** 場面の障害 1 つの入力欄。使わないほうの欄も、書かれたまま持つ。 */
export type FaultDraft = {
  readonly fault: Fault;
  readonly when: When;
  /** 障害を起こす時刻 (秒)。 */
  readonly time: string;
  /** 時刻を変えて試す数。 */
  readonly points: string;
};

export type SceneDraft = {
  readonly load: Load;
  readonly faults: readonly FaultDraft[];
};

/** 場面、検査器が調べる障害の回数の上限、障害の頻度の、入力欄の中身。 */
export type ScenesDraft = {
  readonly scenes: readonly SceneDraft[];
  readonly crashes: string;
  readonly storeFailures: string;
  /** 障害の頻度から、Availability を見積もる。外すと、頻度の欄は読まない。 */
  readonly estimate: boolean;
  /** 処理役の停止が 1 年に起きる回数。 */
  readonly crashesPerYear: string;
  /** 保存先の障害が 1 年に起きる回数。 */
  readonly storeFailuresPerYear: string;
  /** 期限に間に合う実行の割合の目標 (%)。batch だけが使う。 */
  readonly onTimePercent: string;
  /** 通常とピークを、時間の割合で混ぜて見積もる。Web だけが使う。見積もらないあいだは読まない。 */
  readonly mix: boolean;
  /** 時間のうち、ピークが占める割合 (%)。 */
  readonly peakPercent: string;
};

/** 場面と上限と頻度。`Spec` が、この形で持つ。batch の入力は、頻度を持たない。 */
export type Scenes = {
  readonly scenarios: Scenario[];
  readonly faults: FaultBounds;
  /** 見積もらない構成には、この項目がない。 */
  readonly faults_per_year?: FaultsPerYear;
  /** 通常とピークを混ぜない構成には、この項目がない。 */
  readonly peak_share?: number;
};

/** 使わない欄に入れておく値。障害の時刻 (秒) と、試す数。 */
const UNUSED = { time: "60", points: "8" };

/** 見積もりを入れた直後の頻度。処理役の停止は月に 1 回、保存先の障害は年に 1 回。 */
const FIRST_RATES: FaultsPerYear = { processor_crashes: 12, store_failures: 1 };

/**
 * batch で見積もりを入れた直後の頻度。保存先の障害は 0 回にする。
 * batch テンプレートの場面は、保存先の障害を試さない。頻度を入れると、その場面が要る。
 */
const FIRST_BATCH_RATES: FaultsPerYear = {
  processor_crashes: 12,
  store_failures: 0,
};

/** 見積もりを入れた直後の、期限に間に合う実行の割合の目標。 */
const FIRST_ON_TIME = 0.99;

/** 混ぜるを入れた直後の、ピークが占める時間の割合。 */
const FIRST_PEAK_SHARE = 0.1;

/** 足したばかりの障害。処理役の停止を、60 秒に起こす。 */
export const NEW_FAULT: FaultDraft = {
  fault: "processorCrash",
  when: "at",
  ...UNUSED,
};

function faultDraftOf({ fault, at }: TimedFault): FaultDraft {
  switch (at.kind) {
    case "at":
      return { ...UNUSED, fault, when: "at", time: decimal(at.time, 9) };
    case "sweep":
      return { ...UNUSED, fault, when: "sweep", points: decimal(at.points, 9) };
  }
}

/**
 * 場面と上限と頻度を、入力欄の中身にする。頻度のない構成の頻度の欄には、見積もりを入れた直後の値を入れておく。
 *
 * `batch` は、batch の入力だけが渡す。`onTime` は、期限に間に合う実行の割合の目標で、なければ `undefined`。
 */
export function scenesDraftOf(
  scenes: Scenes,
  batch?: { readonly onTime: number | undefined },
): ScenesDraft {
  const { scenarios, faults } = scenes;
  const rates =
    scenes.faults_per_year ??
    (batch === undefined ? FIRST_RATES : FIRST_BATCH_RATES);
  return {
    scenes: scenarios.map((scenario) => ({
      load: scenario.load,
      faults: scenario.faults.map(faultDraftOf),
    })),
    crashes: decimal(faults.processor_crashes, 9),
    storeFailures: decimal(faults.store_failures, 9),
    estimate: scenes.faults_per_year !== undefined,
    crashesPerYear: decimal(rates.processor_crashes, 9),
    storeFailuresPerYear: decimal(rates.store_failures, 9),
    onTimePercent: decimal((batch?.onTime ?? FIRST_ON_TIME) * 100, 9),
    mix: scenes.peak_share !== undefined,
    peakPercent: decimal((scenes.peak_share ?? FIRST_PEAK_SHARE) * 100, 9),
  };
}

/** 有限の数として読めなければ `undefined`。空の欄も読めない。 */
function numberOf(written: string): number | undefined {
  const value = Number(written);
  return written.trim() === "" || !Number.isFinite(value) ? undefined : value;
}

/** エンジンが返す誤りの場所と同じ書き方の、場面の中の場所。 */
export const scenePath = {
  load: (scene: number) => `scenarios[${decimal(scene, 0)}].load`,
  faults: (scene: number) => `scenarios[${decimal(scene, 0)}].faults`,
  at: (scene: number, fault: number) =>
    `${scenePath.faults(scene)}[${decimal(fault, 0)}].at`,
  points: (scene: number, fault: number) =>
    `${scenePath.at(scene, fault)}.points`,
  crashes: "faults.processor_crashes",
  storeFailures: "faults.store_failures",
  crashesPerYear: "faults_per_year.processor_crashes",
  storeFailuresPerYear: "faults_per_year.store_failures",
  /** batch の構成の SLO は、Completion の 1 つだけである。 */
  onTime: "slos[0].on_time",
  peakShare: "peak_share",
} as const;

/** 場面の編集欄が、その下に誤りを出せる場所か。場面の並び全体の誤り (`scenarios`) は含めない。 */
export function isScenePath(path: string): boolean {
  return (
    /^scenarios\[\d+\]\.(load|faults(\[\d+\]\.at(\.points)?)?)$/.test(path) ||
    path === scenePath.crashes ||
    path === scenePath.storeFailures ||
    path === scenePath.crashesPerYear ||
    path === scenePath.storeFailuresPerYear ||
    path === scenePath.onTime ||
    path === scenePath.peakShare
  );
}

/**
 * 入力欄の中身を、場面と上限にする。
 *
 * 数として読めない欄があれば、その場所を並べて断る。値の範囲は見ない。範囲はエンジンが答える。
 */
export function scenesOf(
  draft: ScenesDraft,
): Result<Scenes, readonly string[]> {
  const unreadable: string[] = [];
  const read = (written: string, path: string): number => {
    const value = numberOf(written);
    if (value === undefined) {
      unreadable.push(path);
    }
    return value ?? 0;
  };
  const faults: FaultBounds = {
    processor_crashes: read(draft.crashes, scenePath.crashes),
    store_failures: read(draft.storeFailures, scenePath.storeFailures),
  };
  const scenarios = draft.scenes.map((scene, sceneIndex): Scenario => ({
    load: scene.load,
    faults: scene.faults.map(({ fault, when, time, points }, index) => ({
      fault,
      at:
        when === "at"
          ? { kind: "at", time: read(time, scenePath.at(sceneIndex, index)) }
          : {
              kind: "sweep",
              points: read(points, scenePath.points(sceneIndex, index)),
            },
    })),
  }));
  // 見積もらないあいだは、頻度の欄を読まない。書きかけでも、誤りにしない。
  const rates = draft.estimate
    ? {
        faults_per_year: {
          processor_crashes: read(
            draft.crashesPerYear,
            scenePath.crashesPerYear,
          ),
          store_failures: read(
            draft.storeFailuresPerYear,
            scenePath.storeFailuresPerYear,
          ),
        },
      }
    : {};
  // 混ぜるのは、見積もるときだけである。見積もらないあいだは、割合の欄も読まない。
  const share =
    draft.estimate && draft.mix ? percentOf(draft.peakPercent) : undefined;
  if (draft.estimate && draft.mix && share === undefined) {
    unreadable.push(scenePath.peakShare);
  }
  return unreadable.length > 0
    ? { kind: "err", error: unreadable }
    : {
        kind: "ok",
        value: {
          scenarios,
          faults,
          ...rates,
          ...(share === undefined ? {} : { peak_share: share }),
        },
      };
}

/**
 * 百分率で書いた欄を、割合にする。有限の数として読めなければ `undefined`。目標の欄を読むのに、batch の入力欄が使う。
 *
 * 100 で割った端数を落とす。99.9 は 0.9990000000000001 ではなく、0.999 にする。
 */
export function percentOf(written: string): number | undefined {
  const value = numberOf(written);
  return value === undefined ? undefined : Number((value / 100).toFixed(12));
}

/** 2 つの入力欄の中身が、同じ場面と上限と見積もりを表すか。使わない欄の違いは数えない。 */
export function sameScenes(before: ScenesDraft, now: ScenesDraft): boolean {
  const [a, b] = [scenesOf(before), scenesOf(now)];
  const objective = (draft: ScenesDraft) =>
    draft.estimate ? percentOf(draft.onTimePercent) : undefined;
  return a.kind === "ok" && b.kind === "ok"
    ? JSON.stringify(a.value) === JSON.stringify(b.value) &&
        objective(before) === objective(now)
    : JSON.stringify(before) === JSON.stringify(now);
}
