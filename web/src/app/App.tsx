import { useSyncExternalStore } from "react";
import {
  BATCH_TEXT_FIELDS,
  type BatchField,
  batchFieldAt,
} from "../domain/batchForm";
import { isScenePath } from "../domain/scenes";
import {
  type Field,
  NUMBER_FIELDS,
  fieldAt,
  violationText,
} from "../domain/webForm";
import type { SpecError } from "../generated/SpecError";
import { type Form, type Problem, Screen } from "../ui/Screen";
import type { Store, View } from "./store";

/**
 * 入力欄に結び付く誤りを、欄ごとの文にする。同じ欄の 2 つ目からは捨てる。
 *
 * `fieldAt` は、誤りの場所に当たる欄を返す。`unreadable` は、数として読めなかった欄と、場面の中の場所。
 * `fields` にある名前だけを、欄として扱う。
 */
function fieldErrors<F extends string>(
  fieldAt: (path: string) => F | undefined,
  fields: readonly F[],
  unreadable: readonly string[],
  errors: readonly SpecError[],
  unreadableText: string,
): Readonly<Partial<Record<F, string>>> {
  const texts: Partial<Record<F, string>> = {};
  for (const { path, violation } of errors) {
    const field = fieldAt(path);
    if (field !== undefined && texts[field] === undefined) {
      texts[field] = violationText(violation);
    }
  }
  for (const field of fields) {
    if (unreadable.includes(field)) {
      texts[field] = unreadableText;
    }
  }
  return texts;
}

/** 場面の編集欄に出す誤り。場面の中の場所ごとの文。同じ場所の 2 つ目からは捨てる。 */
function sceneErrors(
  unreadable: readonly string[],
  errors: readonly SpecError[],
): ReadonlyMap<string, string> {
  const texts = new Map<string, string>();
  for (const { path, violation } of errors) {
    if (isScenePath(path) && !texts.has(path)) {
      texts.set(path, violationText(violation));
    }
  }
  for (const path of unreadable.filter(isScenePath)) {
    texts.set(path, "数を書く。");
  }
  return texts;
}

function form(view: View, store: Store): Form | undefined {
  if (view.batch !== undefined) {
    return {
      kind: "batch",
      draft: view.batch.draft,
      errors: fieldErrors<BatchField>(
        batchFieldAt,
        BATCH_TEXT_FIELDS,
        view.batch.unreadable,
        view.errors,
        "数か、05:30 の形の時刻を書く。",
      ),
      sceneErrors: sceneErrors(view.batch.unreadable, view.errors),
      onChange: store.editBatch,
    };
  }
  if (view.draft !== undefined) {
    return {
      kind: "web",
      draft: view.draft,
      errors: fieldErrors<Field>(
        fieldAt,
        NUMBER_FIELDS,
        view.unreadable,
        view.errors,
        "数を書く。",
      ),
      sceneErrors: sceneErrors(view.unreadable, view.errors),
      onChange: store.edit,
    };
  }
  return undefined;
}

function problem({ path, violation }: SpecError): Problem {
  return { path, text: violationText(violation) };
}

/** 入力欄の下に出せない誤り。URL の構成の誤りは、入力欄がないので、すべてここに出す。 */
function problems({
  batch,
  draft,
  errors,
  unreadableUrl,
}: View): readonly Problem[] {
  const inUrl = unreadableUrl?.kind === "invalid" ? unreadableUrl.errors : [];
  const at = batch === undefined ? fieldAt : batchFieldAt;
  // 場面の編集欄は、入力欄があるときだけ出る。
  const editable = batch !== undefined || draft !== undefined;
  return [
    ...inUrl,
    ...errors.filter(
      ({ path }) => at(path) === undefined && !(editable && isScenePath(path)),
    ),
  ].map(problem);
}

function notice({ crashed, unreadableUrl }: View): string | undefined {
  if (crashed) {
    return "エンジンが止まった。ページを読み込み直す。";
  }
  switch (unreadableUrl?.kind) {
    case "invalidJson":
    case "wrongShape":
      return "URL の構成を読めなかった。「既定の構成に戻す」で、既定の構成から始められる。";
    case "invalid":
      return "URL の構成は検証を通らない。「既定の構成に戻す」で、既定の構成から始められる。";
    case undefined:
      return undefined;
  }
}

/** いまの所見を基準にできるか。計算の途中や、入力に誤りがあるあいだは、所見がいまの入力のものではない。 */
function canPin(view: View): boolean {
  return (
    view.assessed !== undefined &&
    !view.busy &&
    view.errors.length === 0 &&
    view.unreadable.length === 0 &&
    (view.batch?.unreadable.length ?? 0) === 0
  );
}

export function App({ store }: { readonly store: Store }) {
  const view = useSyncExternalStore(store.subscribe, store.view);
  return (
    <Screen
      spec={view.spec}
      form={form(view, store)}
      problems={problems(view)}
      assessed={view.assessed}
      changes={view.changes}
      baseline={view.baseline}
      canPin={canPin(view)}
      busy={view.busy}
      notice={notice(view)}
      warning={
        view.unreadableBaseline
          ? "URL の基準の構成を読めなかった。基準なしで開いている。"
          : undefined
      }
      onTemplate={store.choose}
      onReset={store.reset}
      onPin={store.pin}
      onUnpin={store.unpin}
    />
  );
}
