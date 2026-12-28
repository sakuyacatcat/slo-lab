import type { AckOrder } from "../generated/AckOrder";
import type { ServiceTime } from "../generated/ServiceTime";
import type { Spec } from "../generated/Spec";
import type { StoreNodes } from "../generated/StoreNodes";
import type { Violation } from "../generated/Violation";
import { decimal, dividedBy } from "./number";
import type { Result } from "./result";
import { type ScenesDraft, scenesDraftOf, scenesOf } from "./scenes";

/** 数を書く入力欄。画面は、書きかけの文字列のまま持つ (ADR-0004)。 */
export const NUMBER_FIELDS = [
  "normal",
  "peak",
  "replicas",
  "concurrency",
  "processingMs",
  "timeoutSeconds",
  "failoverSeconds",
  "lagSeconds",
  "availabilityPercent",
  "windowDays",
  "latencyMs",
  "latencyPercent",
] as const;

export type NumberField = (typeof NUMBER_FIELDS)[number];
export type Field = NumberField | "maxAttempts";

/** DB の組み方。1 台、同期複製の 2 台、非同期複製の 2 台。 */
export type Db = "single" | "sync" | "async";

/** Web テンプレートの入力欄の中身。 */
export type WebDraft = Readonly<Record<NumberField, string>> & {
  readonly maxAttempts: number;
  readonly db: Db;
  readonly idempotent: boolean;
  /** DB に書き込んでから、response を返す。外すと、response を先に返す。 */
  readonly ackAfterWrite: boolean;
  /** 処理時間が、指数分布でばらつく。外すと、どの request も同じ時間で終わる。 */
  readonly serviceVaries: boolean;
  /** 走らせる場面と、検査する障害の回数の上限。 */
  readonly scenes: ScenesDraft;
};

const DAY = 86_400;

/** App が DB に書き込むのは、処理時間のうちこの割合が過ぎたとき。Web テンプレートの値である。 */
const DB_WRITE_AT = 0.8;

/** 入力欄に出す数。単位を変えたときの端数を落とす。 */
function text(value: number): string {
  return decimal(value, 9);
}

/**
 * `spec` を入力欄の中身にする。Web テンプレートが作る形でなければ断る。
 *
 * 使わない欄には、テンプレートの既定の値を入れる。DB が 1 台のときの failover、同期複製のときの遅れである。
 */
export function draftOf(spec: Spec): Result<WebDraft, "notWebTemplate"> {
  const { delivery, pool, store } = spec.stage;
  const [availability, latency, ...rest] = spec.slos;
  if (
    spec.workload.kind !== "open" ||
    delivery.redelivery.kind !== "clientRetry" ||
    availability?.kind !== "availability" ||
    latency?.kind !== "latency" ||
    rest.length > 0
  ) {
    return { kind: "err", error: "notWebTemplate" };
  }
  const { nodes } = store;
  const standby = nodes.kind === "standby" ? nodes : undefined;
  const lag =
    standby?.replication.kind === "async" ? standby.replication.lag : 1;
  return {
    kind: "ok",
    value: {
      normal: text(spec.workload.normal),
      peak: text(spec.workload.peak),
      replicas: text(pool.replicas),
      concurrency: text(pool.concurrency),
      processingMs: text(serviceSeconds(pool.service) * 1000),
      timeoutSeconds: text(delivery.redelivery.timeout),
      failoverSeconds: text(standby?.failover ?? 30),
      lagSeconds: text(lag),
      availabilityPercent: text(availability.objective * 100),
      windowDays: text(availability.window / DAY),
      latencyMs: text(latency.threshold * 1000),
      latencyPercent: text(latency.objective * 100),
      maxAttempts: delivery.max_attempts,
      db: dbOf(nodes),
      idempotent: store.idempotent_effect,
      ackAfterWrite: delivery.ack.kind === "afterEffect",
      serviceVaries: pool.service.kind === "exponential",
      scenes: scenesDraftOf(spec),
    },
  };
}

/** 処理時間。ばらつくなら平均、一定ならその時間。 */
function serviceSeconds(service: ServiceTime): number {
  switch (service.kind) {
    case "exponential":
      return service.mean;
    case "fixed":
      return service.time;
  }
}

function serviceOf(varies: boolean, seconds: number): ServiceTime {
  return varies
    ? { kind: "exponential", mean: seconds }
    : { kind: "fixed", time: seconds };
}

function dbOf(nodes: StoreNodes): Db {
  switch (nodes.kind) {
    case "single":
      return "single";
    case "standby":
      return nodes.replication.kind;
  }
}

/** いまの DB の組み方で読まれる欄。 */
export function fieldsInUse(db: Db): readonly NumberField[] {
  const unused: readonly NumberField[] = (() => {
    switch (db) {
      case "single":
        return ["failoverSeconds", "lagSeconds"];
      case "sync":
        return ["lagSeconds"];
      case "async":
        return [];
    }
  })();
  return NUMBER_FIELDS.filter((field) => !unused.includes(field));
}

/**
 * 入力欄の中身を `Spec` にする。入力欄にない項目 (書き込む時点) は `base` から写す。
 *
 * 数として読めない欄があれば、その欄を並べて断る。場面の中の欄は、エンジンの誤りと同じ書き方の場所で並べる。
 * 値の範囲は見ない。範囲はエンジンが答える。
 */
export function specOf(
  draft: WebDraft,
  base: Spec,
): Result<Spec, readonly string[]> {
  const numbers = new Map(
    fieldsInUse(draft.db).map((field) => [field, parse(draft[field])]),
  );
  const scenes = scenesOf(draft.scenes);
  const unreadable = [
    ...[...numbers]
      .filter(([, value]) => value === undefined)
      .map(([field]) => field),
    ...(scenes.kind === "err" ? scenes.error : []),
  ];
  if (scenes.kind === "err" || unreadable.length > 0) {
    return { kind: "err", error: unreadable };
  }
  const number = (field: NumberField) => numbers.get(field) ?? 0;
  return {
    kind: "ok",
    value: {
      // 項目の並びは `base` のままにする。同じ構成は、どこから開いても同じ URL になる。
      ...withoutRates(base),
      ...scenes.value,
      stage: {
        delivery: {
          ...base.stage.delivery,
          max_attempts: draft.maxAttempts,
          redelivery: {
            kind: "clientRetry",
            timeout: number("timeoutSeconds"),
          },
          ack: ackOf(draft.ackAfterWrite, base),
        },
        pool: {
          replicas: number("replicas"),
          concurrency: number("concurrency"),
          service: serviceOf(
            draft.serviceVaries,
            dividedBy(number("processingMs"), 1000),
          ),
        },
        store: {
          nodes: nodesOf(
            draft.db,
            number("failoverSeconds"),
            number("lagSeconds"),
          ),
          idempotent_effect: draft.idempotent,
        },
      },
      workload: {
        kind: "open",
        normal: number("normal"),
        peak: number("peak"),
      },
      slos: [
        {
          kind: "availability",
          objective: dividedBy(number("availabilityPercent"), 100),
          window: number("windowDays") * DAY,
        },
        {
          kind: "latency",
          threshold: dividedBy(number("latencyMs"), 1000),
          objective: dividedBy(number("latencyPercent"), 100),
        },
      ],
    },
  };
}

/** `base` から障害の頻度を除いたもの。頻度は、入力欄のものだけを使う。 */
function withoutRates(base: Spec): Spec {
  const { stage, workload, slos, faults, scenarios } = base;
  return { stage, workload, slos, faults, scenarios };
}

/** 有限の数として読めなければ `undefined`。空の欄も読めない。 */
function parse(written: string): number | undefined {
  const value = Number(written);
  return written.trim() === "" || !Number.isFinite(value) ? undefined : value;
}

/**
 * response を返す順番。書き込みのあとに返すなら、書き込む時点は `base` のものを使う。
 * `base` が先に返す構成なら、テンプレートの値にする。
 */
function ackOf(afterWrite: boolean, base: Spec): AckOrder {
  if (!afterWrite) {
    return { kind: "beforeEffect" };
  }
  const { ack } = base.stage.delivery;
  return ack.kind === "afterEffect"
    ? ack
    : { kind: "afterEffect", effect_at: DB_WRITE_AT };
}

function nodesOf(db: Db, failover: number, lag: number): StoreNodes {
  switch (db) {
    case "single":
      return { kind: "single" };
    case "sync":
      return { kind: "standby", replication: { kind: "sync" }, failover };
    case "async":
      return { kind: "standby", replication: { kind: "async", lag }, failover };
  }
}

const PATHS: Readonly<Record<string, Field>> = {
  "workload.normal": "normal",
  "workload.peak": "peak",
  "stage.pool.replicas": "replicas",
  "stage.pool.concurrency": "concurrency",
  "stage.pool.service.mean": "processingMs",
  "stage.pool.service.time": "processingMs",
  "stage.delivery.redelivery.timeout": "timeoutSeconds",
  "stage.delivery.max_attempts": "maxAttempts",
  "stage.store.nodes.failover": "failoverSeconds",
  "stage.store.nodes.replication.lag": "lagSeconds",
  "slos[0].objective": "availabilityPercent",
  "slos[0].window": "windowDays",
  "slos[1].threshold": "latencyMs",
  "slos[1].objective": "latencyPercent",
};

/** エンジンが返した誤りの場所に当たる入力欄。入力欄にない項目なら `undefined`。 */
export function fieldAt(path: string): Field | undefined {
  return Object.hasOwn(PATHS, path) ? PATHS[path] : undefined;
}

/** 検証の誤りを、入力欄の下に出す文にする。範囲の数字は書かない。範囲を持つのはエンジンだけである。 */
export function violationText(violation: Violation): string {
  switch (violation.kind) {
    case "outOfRange":
      return "受け入れられる範囲の外にある。";
    case "zero":
      return "0 は書けない。";
    case "peakBelowNormal":
      return "ピークは、通常の到着率以上にする。";
    case "workloadMismatch":
      return "この構成の負荷の形では、意味を持たない。";
    case "faultsExceedBounds":
      return "場面の障害の回数が、検査する障害の回数の上限を超えている。";
    case "noScenario":
      return "SLO を測る場面がない。";
    case "exceedsShare":
      return "Worker 1 台の担当分を超えている。";
    case "tooManyScenarios":
      return "場面が多すぎる。";
    case "tooManySweepRuns":
      return "1 つの場面で、時刻を変えて試す組が多すぎる。";
    case "unknownField":
      return "知らない項目である。名前の書き間違いでないか確かめる。";
    case "tooManyFaults":
      return "障害の回数の上限が大きすぎる。";
    case "tooManySlos":
      return "SLO が多すぎる。";
    case "tooMuchWork":
      return "Item の数と届ける回数が多すぎて、ブラウザでは走らせられない。Item を減らすか、届ける回数を減らす。";
  }
}
