export type Result<T, E> =
  | { readonly kind: "ok"; readonly value: T }
  | { readonly kind: "err"; readonly error: E };

export function collect<T, E>(
  results: readonly Result<T, E>[],
): Result<readonly T[], readonly E[]> {
  const values: T[] = [];
  const errors: E[] = [];
  for (const result of results) {
    switch (result.kind) {
      case "ok":
        values.push(result.value);
        break;
      case "err":
        errors.push(result.error);
        break;
    }
  }
  return errors.length === 0
    ? { kind: "ok", value: values }
    : { kind: "err", error: errors };
}
