import {
  type BatchDraft,
  batchDraftOf,
  batchInputOf,
} from "../domain/batchForm";
import { type Change, changes } from "../domain/change";
import {
  baseHashOf,
  baseTextIn,
  batchBaseHashOf,
  batchBaseTextIn,
  batchHashOf,
  batchTextIn,
  hashOf,
  specTextIn,
} from "../domain/url";
import { type WebDraft, draftOf, specOf } from "../domain/webForm";
import type { AssessRequest } from "../generated/AssessRequest";
import type { AssessResponse } from "../generated/AssessResponse";
import type { Batch } from "../generated/Batch";
import type { BatchInput } from "../generated/BatchInput";
import type { BatchResponse } from "../generated/BatchResponse";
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
  readonly defaultBatchSpec: () => Promise<BatchResponse>;
  readonly batchSpec: (json: string) => Promise<BatchResponse>;
  readonly assess: (request: AssessRequest) => Promise<AssessResponse>;
};

/** 入力欄を持つ構成の種類。 */
export type Template = "web" | "batch";

/** 所見を出した構成が、どの入力から来たか。URL に書くものが変わる。 */
type Source =
  | { readonly kind: "spec" }
  | { readonly kind: "batch"; readonly input: BatchInput };

/** 基準にした構成の入力欄。 */
export type BaselineForm =
  | { readonly kind: "web"; readonly draft: WebDraft }
  | { readonly kind: "batch"; readonly draft: BatchDraft };

/** 比べる相手。固定した時点の構成と、その所見。 */
export type Baseline = {
  readonly spec: Spec;
  readonly findings: readonly Finding[];
  /** テンプレートの入力から作った構成でなければ `undefined`。 */
  readonly form: BaselineForm | undefined;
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
  /** batch テンプレートの入力欄。batch の入力から開いた構成だけが持つ。 */
  readonly batch:
    | {
        readonly draft: BatchDraft;
        /** 数や時刻として読めなかった欄。欄の名前か、場面の中の場所。 */
        readonly unreadable: readonly string[];
      }
    | undefined;
  /** いまの入力欄から作った構成。読めない欄があるあいだは、最後に作れた構成。 */
  readonly spec: Spec | undefined;
  /** 数として読めなかった欄。欄の名前か、場面の中の場所。 */
  readonly unreadable: readonly string[];
  /** いまの構成を、エンジンが検証で断った誤り。 */
  readonly errors: readonly SpecError[];
  readonly assessed:
    { readonly spec: Spec; readonly findings: readonly Finding[] } | undefined;
  /** 基準があれば基準との、なければ直前の所見との違い。 */
  readonly changes: readonly Change[];
  /** 比べる相手。固定していなければ `undefined`。 */
  readonly baseline: Baseline | undefined;
  readonly busy: boolean;
  /** URL の構成が読めなかった。 */
  readonly unreadableUrl: ParseError | undefined;
  /** URL の基準が読めなかった。基準なしで開いている。 */
  readonly unreadableBaseline: boolean;
  /** エンジンの呼び出しが失敗した。Worker が止まった、など。 */
  readonly crashed: boolean;
};

const EMPTY: View = {
  base: undefined,
  draft: undefined,
  batch: undefined,
  spec: undefined,
  unreadable: [],
  errors: [],
  assessed: undefined,
  changes: [],
  baseline: undefined,
  busy: true,
  unreadableUrl: undefined,
  unreadableBaseline: false,
  crashed: false,
};

function formOf(spec: Spec, source: Source): BaselineForm | undefined {
  if (source.kind === "batch") {
    return { kind: "batch", draft: batchDraftOf(source.input) };
  }
  const draft = draftOf(spec);
  return draft.kind === "ok" ? { kind: "web", draft: draft.value } : undefined;
}

function hashFor(spec: Spec, source: Source): string {
  return source.kind === "batch" ? batchHashOf(source.input) : hashOf(spec);
}

function baseHashFor(spec: Spec, source: Source): string {
  return source.kind === "batch"
    ? batchBaseHashOf(source.input)
    : baseHashOf(spec);
}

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
  // いま出している所見と、基準の、出どころ。URL を書くのに使う。
  let assessedSource: Source = { kind: "spec" };
  let baselineSource: Source = { kind: "spec" };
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

  /** いまの所見と基準を開き直せるように、URL の `#` から後ろを書き換える。 */
  function writeHash() {
    const { assessed, baseline } = view;
    if (assessed === undefined) {
      return;
    }
    const base =
      baseline === undefined ? "" : baseHashFor(baseline.spec, baselineSource);
    shell.replaceHash(`${hashFor(assessed.spec, assessedSource)}${base}`);
  }

  /** `source` は、この構成の出どころ。所見が出たら、URL を書き換える。 */
  async function assess(spec: Spec, source: Source) {
    const request = ++latest;
    set({ busy: true });
    const response = await engine.assess({ spec, seed: SEED });
    if (request !== latest) {
      return;
    }
    switch (response.kind) {
      case "ok": {
        const before = view.baseline?.findings ?? view.assessed?.findings;
        assessedSource = source;
        set({
          busy: false,
          errors: [],
          assessed: { spec, findings: response.value },
          changes: changes(before ?? [], response.value),
        });
        writeHash();
        break;
      }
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
      batch: undefined,
      unreadable: [],
      unreadableUrl: undefined,
      // 別の構成を開いた。前の構成の所見とは比べない。
      assessed: undefined,
    });
    assess(spec, { kind: "spec" }).catch(fail);
  }

  function openBatch({ input, spec }: Batch) {
    set({
      base: spec,
      spec,
      draft: undefined,
      batch: { draft: batchDraftOf(input), unreadable: [] },
      unreadable: [],
      unreadableUrl: undefined,
      // 別の構成を開いた。前の構成の所見とは比べない。
      assessed: undefined,
    });
    assess(spec, { kind: "batch", input }).catch(fail);
  }

  async function loadBatch(response: Promise<BatchResponse>) {
    const loaded = await response;
    switch (loaded.kind) {
      case "ok":
        openBatch(loaded.value);
        break;
      case "err":
        set({ busy: false, unreadableUrl: loaded.error });
        break;
    }
  }

  /** 入力から構成を作り、所見を出す。入力欄の中身は、書かれたままにする。 */
  async function build(input: BatchInput) {
    const request = ++latest;
    set({ busy: true });
    const response = await engine.batchSpec(JSON.stringify(input));
    if (request !== latest) {
      return;
    }
    switch (response.kind) {
      case "ok":
        set({ spec: response.value.spec });
        await assess(response.value.spec, {
          kind: "batch",
          input: response.value.input,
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

  function loadDefault(template: Template) {
    cancel();
    set({ busy: true });
    switch (template) {
      case "web":
        load(engine.defaultWebSpec()).catch(fail);
        break;
      case "batch":
        loadBatch(engine.defaultBatchSpec()).catch(fail);
        break;
    }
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

  /** URL にあった基準を読み、所見を求めて、基準にする。読めなければ、基準なしで続ける。 */
  async function loadBaseline(kind: Template, text: string | undefined) {
    if (text === undefined) {
      return;
    }
    const loaded =
      kind === "batch"
        ? await engine.batchSpec(text)
        : await engine.parseSpec(text);
    if (loaded.kind === "err") {
      set({ unreadableBaseline: true });
      return;
    }
    const source: Source =
      "input" in loaded.value
        ? { kind: "batch", input: loaded.value.input }
        : { kind: "spec" };
    const spec = "spec" in loaded.value ? loaded.value.spec : loaded.value;
    const response = await engine.assess({ spec, seed: SEED });
    if (response.kind === "err") {
      set({ unreadableBaseline: true });
      return;
    }
    baselineSource = source;
    const findings = response.value;
    set({
      baseline: { spec, findings, form: formOf(spec, source) },
      changes: changes(findings, view.assessed?.findings ?? []),
    });
    writeHash();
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
      const hash = shell.hash();
      const batch = batchTextIn(hash);
      if (batch !== undefined) {
        const base = batchBaseTextIn(hash);
        loadBatch(engine.batchSpec(batch))
          .then(() => loadBaseline("batch", base))
          .catch(fail);
        return;
      }
      const text = specTextIn(hash);
      const base = text === undefined ? undefined : baseTextIn(hash);
      load(
        text === undefined ? engine.defaultWebSpec() : engine.parseSpec(text),
      )
        .then(() => loadBaseline("web", base))
        .catch(fail);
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
            assess(spec.value, { kind: "spec" }).catch(fail);
          }, SETTLE_MS);
          break;
      }
    },
    /** batch の入力欄が書き換えられた。入力が止まってから、エンジンを呼ぶ。 */
    editBatch: (draft: BatchDraft) => {
      if (view.batch === undefined) {
        return;
      }
      cancel();
      const input = batchInputOf(draft);
      switch (input.kind) {
        case "err":
          // 待っている応答があっても、いまの入力の結果ではない。
          latest++;
          set({ batch: { draft, unreadable: input.error }, busy: false });
          break;
        case "ok":
          set({ batch: { draft, unreadable: [] } });
          cancel = shell.later(() => {
            build(input.value).catch(fail);
          }, SETTLE_MS);
          break;
      }
    },
    /** いま出している所見の構成を、比べる相手にする。 */
    pin: () => {
      const { assessed } = view;
      if (assessed === undefined) {
        return;
      }
      baselineSource = assessedSource;
      set({
        baseline: { ...assessed, form: formOf(assessed.spec, assessedSource) },
        changes: changes(assessed.findings, assessed.findings),
        unreadableBaseline: false,
      });
      writeHash();
    },
    /** 比べるのをやめる。 */
    unpin: () => {
      set({ baseline: undefined, changes: [], unreadableBaseline: false });
      writeHash();
    },
    /** テンプレートを選び、その既定の構成を開く。別のテンプレートの構成とは比べないので、基準は外す。 */
    choose: (template: Template) => {
      set({ baseline: undefined, unreadableBaseline: false });
      loadDefault(template);
    },
    /** いまのテンプレートの既定の構成に戻す。 */
    reset: () => {
      loadDefault(view.batch === undefined ? "web" : "batch");
    },
  };
}

export type Store = ReturnType<typeof createStore>;
