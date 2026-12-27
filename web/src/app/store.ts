import { type Change, changes } from "../domain/change";
import { hashOf, specTextIn } from "../domain/url";
import {
  type NumberField,
  type WebDraft,
  draftOf,
  specOf,
} from "../domain/webForm";
import type { AssessRequest } from "../generated/AssessRequest";
import type { AssessResponse } from "../generated/AssessResponse";
import type { Finding } from "../generated/Finding";
import type { ParseError } from "../generated/ParseError";
import type { Spec } from "../generated/Spec";
import type { SpecError } from "../generated/SpecError";
import type { SpecResponse } from "../generated/SpecResponse";

/** どの構成も、この seed で走らせる。同じ URL を開いた人が、同じ数字を見る (ADR-0005)。 */
const SEED = 1;

/** 入力が止まってから、エンジンを呼ぶまでの時間。 */
const SETTLE_MS = 200;

export type Engine = {
  readonly defaultWebSpec: () => Promise<SpecResponse>;
  readonly parseSpec: (json: string) => Promise<SpecResponse>;
  readonly assess: (request: AssessRequest) => Promise<AssessResponse>;
};

/** 画面の外の世界。URL と時計。 */
export type Shell = {
  readonly hash: () => string;
  readonly replaceHash: (hash: string) => void;
  /** `milliseconds` たったら `run` を呼ぶ。返した関数を呼ぶと、取り消す。 */
  readonly later: (run: () => void, milliseconds: number) => () => void;
};

export type View = {
  /** 入力欄にない項目を写す元の構成。読み込むまでは `undefined`。 */
  readonly base: Spec | undefined;
  readonly draft: WebDraft | undefined;
  /** いまの入力欄から作った構成。読めない欄があるあいだは、最後に作れた構成。 */
  readonly spec: Spec | undefined;
  readonly unreadable: readonly NumberField[];
  /** いまの構成を、エンジンが検証で断った誤り。 */
  readonly errors: readonly SpecError[];
  readonly assessed:
    { readonly spec: Spec; readonly findings: readonly Finding[] } | undefined;
  readonly changes: readonly Change[];
  readonly busy: boolean;
  /** URL の構成が読めなかった。 */
  readonly unreadableUrl: ParseError | undefined;
  /** エンジンの呼び出しが失敗した。Worker が止まった、など。 */
  readonly crashed: boolean;
};

const EMPTY: View = {
  base: undefined,
  draft: undefined,
  spec: undefined,
  unreadable: [],
  errors: [],
  assessed: undefined,
  changes: [],
  busy: true,
  unreadableUrl: undefined,
  crashed: false,
};

/**
 * 画面の状態。入力を受け取り、エンジンを呼び、URL を書き換える。
 *
 * React の外に置く。部品は `view` を描き、`edit` と `reset` を呼ぶだけにする。
 */
export function createStore(engine: Engine, shell: Shell) {
  let view = EMPTY;
  let cancel = () => {};
  // 遅れて届いた古い応答を捨てるための番号。
  let latest = 0;
  const listeners = new Set<() => void>();

  function set(next: Partial<View>) {
    view = { ...view, ...next };
    for (const listener of listeners) {
      listener();
    }
  }

  function fail() {
    set({ busy: false, crashed: true });
  }

  async function assess(spec: Spec) {
    const request = ++latest;
    set({ busy: true });
    const response = await engine.assess({ spec, seed: SEED });
    if (request !== latest) {
      return;
    }
    switch (response.kind) {
      case "ok":
        shell.replaceHash(hashOf(spec));
        set({
          busy: false,
          errors: [],
          assessed: { spec, findings: response.value },
          changes: changes(view.assessed?.findings ?? [], response.value),
        });
        break;
      case "err":
        set({
          busy: false,
          errors:
            response.error.kind === "invalid" ? response.error.errors : [],
          crashed: response.error.kind !== "invalid",
        });
        break;
    }
  }

  function open(spec: Spec) {
    const draft = draftOf(spec);
    set({
      base: spec,
      spec,
      draft: draft.kind === "ok" ? draft.value : undefined,
      unreadable: [],
      unreadableUrl: undefined,
    });
    assess(spec).catch(fail);
  }

  async function load(response: Promise<SpecResponse>) {
    const loaded = await response;
    switch (loaded.kind) {
      case "ok":
        open(loaded.value);
        break;
      case "err":
        set({ busy: false, unreadableUrl: loaded.error });
        break;
    }
  }

  return {
    subscribe: (listener: () => void) => {
      listeners.add(listener);
      return () => {
        listeners.delete(listener);
      };
    },
    view: () => view,
    /** URL に構成があれば、それを開く。なければ、既定の構成を開く。 */
    start: () => {
      const text = specTextIn(shell.hash());
      load(
        text === undefined ? engine.defaultWebSpec() : engine.parseSpec(text),
      ).catch(fail);
    },
    /** 入力欄が書き換えられた。入力が止まってから、エンジンを呼ぶ。 */
    edit: (draft: WebDraft) => {
      const { base } = view;
      if (base === undefined) {
        return;
      }
      cancel();
      const spec = specOf(draft, base);
      switch (spec.kind) {
        case "err":
          // 待っている応答があっても、いまの入力の結果ではない。
          latest++;
          set({ draft, unreadable: spec.error, busy: false });
          break;
        case "ok":
          set({ draft, unreadable: [], spec: spec.value });
          cancel = shell.later(() => {
            assess(spec.value).catch(fail);
          }, SETTLE_MS);
          break;
      }
    },
    /** 既定の構成に戻す。 */
    reset: () => {
      cancel();
      set({ busy: true });
      load(engine.defaultWebSpec()).catch(fail);
    },
  };
}

export type Store = ReturnType<typeof createStore>;
