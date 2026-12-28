/**
 * 入力欄の下に出す、基準との違い。同じなら `undefined`。
 *
 * `before` は、基準にした構成のその欄の中身。基準がその欄を使っていなければ `undefined` を渡す。
 * 数として読める中身どうしは、数で比べる。`5` と `5.0` は同じである。
 */
export function fieldHint(
  before: string | undefined,
  now: string,
): string | undefined {
  if (before === undefined) {
    return "基準では使っていない。";
  }
  return same(before, now) ? undefined : `基準は ${before}`;
}

function same(before: string, now: string): boolean {
  const [a, b] = [before.trim(), now.trim()];
  if (a === b) {
    return true;
  }
  const [x, y] = [Number(a), Number(b)];
  return a !== "" && b !== "" && Number.isFinite(x) && x === y;
}

/** 切り替えの、基準との違い。同じなら `undefined`。 */
export function toggleHint(before: boolean, now: boolean): string | undefined {
  if (before === now) {
    return undefined;
  }
  return before ? "基準は入" : "基準は切";
}
