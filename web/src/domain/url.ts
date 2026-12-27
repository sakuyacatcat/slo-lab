import type { BatchInput } from "../generated/BatchInput";
import type { Spec } from "../generated/Spec";

const SPEC = "spec=";
const BATCH = "batch=";

/** `Spec` を、URL の `#` から後ろに置く文字列にする。`#` の後ろはサーバーに送られない。 */
export function hashOf(spec: Spec): string {
  return `#${SPEC}${encodeURIComponent(JSON.stringify(spec))}`;
}

/** batch テンプレートの入力を、URL の `#` から後ろに置く文字列にする。 */
export function batchHashOf(input: BatchInput): string {
  return `#${BATCH}${encodeURIComponent(JSON.stringify(input))}`;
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
