import { useSyncExternalStore } from "react";
import {
  type Field,
  type NumberField,
  fieldAt,
  violationText,
} from "../domain/webForm";
import type { SpecError } from "../generated/SpecError";
import type { FieldErrors } from "../ui/Inputs";
import { type Problem, Screen } from "../ui/Screen";
import type { Store, View } from "./store";

/** 入力欄に結び付く誤りを、欄ごとの文にする。同じ欄の 2 つ目からは捨てる。 */
function fieldErrors(
  unreadable: readonly NumberField[],
  errors: readonly SpecError[],
): FieldErrors {
  const texts = new Map<Field, string>();
  for (const { path, violation } of errors) {
    const field = fieldAt(path);
    if (field !== undefined && !texts.has(field)) {
      texts.set(field, violationText(violation));
    }
  }
  for (const field of unreadable) {
    texts.set(field, "数を書く。");
  }
  return Object.fromEntries(texts);
}

function problem({ path, violation }: SpecError): Problem {
  return { path, text: violationText(violation) };
}

/** 入力欄の下に出せない誤り。URL の構成の誤りは、入力欄がないので、すべてここに出す。 */
function problems({ errors, unreadableUrl }: View): readonly Problem[] {
  const inUrl = unreadableUrl?.kind === "invalid" ? unreadableUrl.errors : [];
  return [
    ...inUrl,
    ...errors.filter(({ path }) => fieldAt(path) === undefined),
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

export function App({ store }: { readonly store: Store }) {
  const view = useSyncExternalStore(store.subscribe, store.view);
  return (
    <Screen
      spec={view.spec}
      draft={view.draft}
      fieldErrors={fieldErrors(view.unreadable, view.errors)}
      problems={problems(view)}
      assessed={view.assessed}
      changes={view.changes}
      busy={view.busy}
      notice={notice(view)}
      onChange={store.edit}
      onReset={store.reset}
    />
  );
}
