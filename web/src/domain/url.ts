import type { Spec } from "../generated/Spec";

const KEY = "spec=";

/** `Spec` を、URL の `#` から後ろに置く文字列にする。`#` の後ろはサーバーに送られない。 */
export function hashOf(spec: Spec): string {
  return `#${KEY}${encodeURIComponent(JSON.stringify(spec))}`;
}

/**
 * URL の `#` から後ろにある `Spec` の JSON。なければ `undefined`。
 *
 * 中身は確かめない。読めるかどうかは、エンジンが答える。
 */
export function specTextIn(hash: string): string | undefined {
  const encoded = hash
    .replace(/^#/, "")
    .split("&")
    .find((part) => part.startsWith(KEY))
    ?.slice(KEY.length);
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
