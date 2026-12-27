import { describe, expect, it } from "vitest";
import init, { defaultWebSpec, parseSpec } from "../../wasm/slo_wasm.js";
import wasm from "../../wasm/slo_wasm_bg.wasm?url&inline";
import {
  type NumberField,
  type WebDraft,
  NUMBER_FIELDS,
  draftOf,
  fieldAt,
  specOf,
} from "../domain/webForm";
import { parseSpecResponse } from "../engine/parse";

await init({ module_or_path: fetch(wasm) });

const loaded = parseSpecResponse(defaultWebSpec());
const base = loaded.kind === "ok" ? loaded.value : undefined;
const opened = base === undefined ? undefined : draftOf(base);
const defaults = opened?.kind === "ok" ? opened.value : undefined;

/** 既定の入力欄を書き換えて実物の Wasm に検証させ、誤りの場所に当たる入力欄を並べる。 */
function rejected(changed: Partial<WebDraft>): readonly (string | undefined)[] {
  if (base === undefined || defaults === undefined) {
    return ["既定の構成を読めない"];
  }
  const spec = specOf({ ...defaults, ...changed, db: "async" }, base);
  if (spec.kind === "err") {
    return ["数として読めない"];
  }
  const response = parseSpecResponse(parseSpec(JSON.stringify(spec.value)));
  return response.kind === "err" && response.error.kind === "invalid"
    ? response.error.errors.map(({ path }) => fieldAt(path))
    : [];
}

describe("fieldAt", () => {
  describe("実物の Wasm が返す誤りの場所を、書いた入力欄に結び付ける", () => {
    it("同値分割: 既定の構成の入力欄 → 誤りがない", () => {
      expect(rejected({})).toEqual([]);
    });
    it.each(NUMBER_FIELDS.map((field) => [field]))(
      "デシジョンテーブル: %s の欄だけに -1 を書く → その欄の誤りだけが返る",
      (field: NumberField) => {
        // 通常の到着率を負にすると、ピークは通常以上なので、ピークの誤りは出ない。
        expect(rejected({ [field]: "-1" })).toEqual([field]);
      },
    );
    it("境界値: 送信回数の上限を 0 と 11 にする → 送信回数の欄の誤り", () => {
      expect([
        rejected({ maxAttempts: 0 }),
        rejected({ maxAttempts: 11 }),
      ]).toEqual([["maxAttempts"], ["maxAttempts"]]);
    });
    it("同値分割: ピークを通常より小さくする → ピークの欄の誤り", () => {
      expect(rejected({ normal: "200", peak: "100" })).toEqual(["peak"]);
    });
  });
});
