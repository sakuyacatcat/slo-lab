import type { BatchInput } from "../generated/BatchInput";
import type { Spec } from "../generated/Spec";

const SPEC = "spec=";
const BATCH = "batch=";
const BASE = "base=";
const BATCH_BASE = "basebatch=";

function part(key: string, value: unknown): string {
  return `${key}${encodeURIComponent(JSON.stringify(value))}`;
}

/** `Spec` を、URL の `#` から後ろに置く文字列にする。`#` の後ろはサーバーに送られない。 */
export function hashOf(spec: Spec): string {
  return `#${part(SPEC, spec)}`;
}

/** batch テンプレートの入力を、URL の `#` から後ろに置く文字列にする。 */
export function batchHashOf(input: BatchInput): string {
  return `#${part(BATCH, input)}`;
}

/** 比べる相手の構成。`hashOf` か `batchHashOf` の後ろに足す。 */
export function baseHashOf(spec: Spec): string {
  return `&${part(BASE, spec)}`;
}

/** 比べる相手の、batch テンプレートの入力。`batchHashOf` の後ろに足す。 */
export function batchBaseHashOf(input: BatchInput): string {
  return `&${part(BATCH_BASE, input)}`;
}

function textIn(hash: string, key: string): string | undefined {
  const encoded = hash
    .replace(/^#/, "")
    .split("&")
    .find((part) => part.startsWith(key))
    ?.slice(key.length);
  if (encoded === undefined) {
    return undefined;
  }
  try {
    return decodeURIComponent(encoded);
  } catch {
    // % の後ろが 16 進数でない、など。そのまま渡せば、エンジンが JSON でないと答える。
    return encoded;
  }
}

/**
 * URL の `#` から後ろにある `Spec` の JSON。なければ `undefined`。
 *
 * 中身は確かめない。読めるかどうかは、エンジンが答える。
 */
export function specTextIn(hash: string): string | undefined {
  return textIn(hash, SPEC);
}

/** URL の `#` から後ろにある、batch テンプレートの入力の JSON。なければ `undefined`。中身は確かめない。 */
export function batchTextIn(hash: string): string | undefined {
  return textIn(hash, BATCH);
}

/** URL の `#` から後ろにある、比べる相手の `Spec` の JSON。なければ `undefined`。中身は確かめない。 */
export function baseTextIn(hash: string): string | undefined {
  return textIn(hash, BASE);
}

/** URL の `#` から後ろにある、比べる相手の batch の入力の JSON。なければ `undefined`。中身は確かめない。 */
export function batchBaseTextIn(hash: string): string | undefined {
  return textIn(hash, BATCH_BASE);
}
