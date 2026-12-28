import type { BatchInput } from "../generated/BatchInput";
import { clock, decimal, secondsOfClock } from "./number";
import type { Result } from "./result";
import {
  type ScenesDraft,
  percentOf,
  scenePath,
  scenesDraftOf,
  scenesOf,
} from "./scenes";

/** 文字を書く入力欄。画面は、書きかけの文字列のまま持つ (ADR-0004)。 */
export const BATCH_TEXT_FIELDS = [
  "records",
  "workers",
  "recordsPerSecond",
  "checkpointInterval",
  "start",
  "deadline",
  "visibilityTimeout",
] as const;

export type BatchTextField = (typeof BATCH_TEXT_FIELDS)[number];
export type BatchField = BatchTextField | "maxAttempts";

/** batch テンプレートの入力欄の中身。`start` と `deadline` は `05:02` の形の時刻。 */
export type BatchDraft = Readonly<Record<BatchTextField, string>> & {
  readonly maxAttempts: number;
  /** checkpoint から再開する。外すと、Worker 1 台の担当分をやり直す。 */
  readonly checkpoint: boolean;
  /** 再配信までの時間を自分で決める。外すと、テンプレートが決める。 */
  readonly ownTimeout: boolean;
  readonly idempotent: boolean;
  /** Storage に書き込んでから、ack を返す。外すと、ack を先に返す。 */
  readonly ackAfterWrite: boolean;
  /** Item の処理時間が、指数分布でばらつく。外すと、どの Item も同じ時間で終わる。 */
  readonly serviceVaries: boolean;
  /** 走らせる場面と、検査する障害の回数の上限。 */
  readonly scenes: ScenesDraft;
};

/** 使わない欄に入れておく値。checkpoint の間隔と、再配信までの秒数。 */
const UNUSED = { checkpointInterval: 1000, visibilityTimeout: 120 };

function text(value: number): string {
  return decimal(value, 9);
}

/**
 * 入力を、入力欄の中身にする。
 *
 * エンジンの応答の入力は、場面と上限をいつも持つ。持たない入力は、場面なし、上限 0 回として出す。
 */
export function batchDraftOf(input: BatchInput): BatchDraft {
  return {
    records: text(input.records),
    workers: text(input.workers),
    recordsPerSecond: text(input.records_per_second),
    checkpointInterval: text(
      input.checkpoint_interval ?? UNUSED.checkpointInterval,
    ),
    start: clock(input.start),
    deadline: clock(input.deadline),
    visibilityTimeout: text(
      input.visibility_timeout ?? UNUSED.visibilityTimeout,
    ),
    maxAttempts: input.max_attempts,
    checkpoint: input.checkpoint_interval !== null,
    ownTimeout: input.visibility_timeout !== null,
    idempotent: input.idempotent_write,
    ackAfterWrite: !input.ack_before_write,
    serviceVaries: input.varying_service,
    scenes: scenesDraftOf(
      {
        scenarios: input.scenarios ?? [],
        faults: input.faults ?? { processor_crashes: 0, store_failures: 0 },
        // 見積もるのは、目標と頻度がどちらも書いてある入力だけである (ADR-0048)。
        ...(input.on_time !== undefined && input.faults_per_year !== undefined
          ? { faults_per_year: input.faults_per_year }
          : {}),
      },
      { onTime: input.on_time },
    ),
  };
}

/** いまの切り替えで読まれる欄。 */
export function batchFieldsInUse(
  draft: Pick<BatchDraft, "checkpoint" | "ownTimeout">,
): readonly BatchTextField[] {
  return BATCH_TEXT_FIELDS.filter(
    (field) =>
      (field !== "checkpointInterval" || draft.checkpoint) &&
      (field !== "visibilityTimeout" || draft.ownTimeout),
  );
}

/** 有限の数として読めなければ `undefined`。空の欄も読めない。 */
function numberOf(written: string): number | undefined {
  const value = Number(written);
  return written.trim() === "" || !Number.isFinite(value) ? undefined : value;
}

function read(field: BatchTextField, written: string): number | undefined {
  return field === "start" || field === "deadline"
    ? secondsOfClock(written)
    : numberOf(written);
}

/**
 * 入力欄の中身を、テンプレートの入力にする。
 *
 * 数や時刻として読めない欄があれば、その欄を並べて断る。場面の中の欄は、エンジンの誤りと同じ書き方の場所で並べる。
 * 値の範囲は見ない。範囲はエンジンが答える。
 */
export function batchInputOf(
  draft: BatchDraft,
): Result<BatchInput, readonly string[]> {
  const numbers = new Map(
    batchFieldsInUse(draft).map((field) => [field, read(field, draft[field])]),
  );
  const scenes = scenesOf(draft.scenes);
  // 見積もらないあいだは、目標の欄を読まない。
  const onTime = draft.scenes.estimate
    ? percentOf(draft.scenes.onTimePercent)
    : undefined;
  const unreadable = [
    ...[...numbers]
      .filter(([, value]) => value === undefined)
      .map(([field]) => field),
    ...(scenes.kind === "err" ? scenes.error : []),
    ...(draft.scenes.estimate && onTime === undefined
      ? [scenePath.onTime]
      : []),
  ];
  if (scenes.kind === "err" || unreadable.length > 0) {
    return { kind: "err", error: unreadable };
  }
  const rates = scenes.value.faults_per_year;
  const number = (field: BatchTextField) => numbers.get(field) ?? 0;
  return {
    kind: "ok",
    value: {
      records: number("records"),
      workers: number("workers"),
      records_per_second: number("recordsPerSecond"),
      checkpoint_interval: draft.checkpoint
        ? number("checkpointInterval")
        : null,
      start: number("start"),
      deadline: number("deadline"),
      visibility_timeout: draft.ownTimeout ? number("visibilityTimeout") : null,
      max_attempts: draft.maxAttempts,
      idempotent_write: draft.idempotent,
      ack_before_write: !draft.ackAfterWrite,
      varying_service: draft.serviceVaries,
      scenarios: scenes.value.scenarios,
      faults: scenes.value.faults,
      // 目標と頻度は、見積もる入力だけが持つ。書かなければ、項目そのものを書かない。
      ...(onTime !== undefined && rates !== undefined
        ? { on_time: onTime, faults_per_year: rates }
        : {}),
    },
  };
}

/**
 * エンジンが返した誤りの場所。入力の項目の名前か、入力から作った構成の中の場所である。
 *
 * 構成の中の場所は、その値を決めている入力欄に結び付ける。
 */
const PATHS: Readonly<Record<string, BatchField>> = {
  records: "records",
  workers: "workers",
  records_per_second: "recordsPerSecond",
  checkpoint_interval: "checkpointInterval",
  start: "start",
  deadline: "deadline",
  visibility_timeout: "visibilityTimeout",
  max_attempts: "maxAttempts",
  "slos[0].deadline": "deadline",
  "stage.delivery.redelivery.timeout": "visibilityTimeout",
};

/** エンジンが返した誤りの場所に当たる入力欄。入力欄にない項目なら `undefined`。 */
export function batchFieldAt(path: string): BatchField | undefined {
  return Object.hasOwn(PATHS, path) ? PATHS[path] : undefined;
}
