// @typescript-eslint/consistent-type-assertions。型を使う規則が、.tsx にも当たる。
export function Asserted({ value }: { readonly value: unknown }) {
  return <p>{value as string}</p>;
}
