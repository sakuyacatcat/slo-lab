export function f(kind: "ok" | "err"): number {
  switch (kind) {
    case "ok":
      return 1;
  }
  return 0;
}
