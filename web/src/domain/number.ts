/** 整数に丸め、3 桁ごとにコンマを入れる。 */
export function count(value: number): string {
  const rounded = Math.round(value);
  const digits = String(Math.abs(rounded)).replace(/\B(?=(\d{3})+$)/g, ",");
  return rounded < 0 ? `-${digits}` : digits;
}

/** 小数点以下 `digits` 桁までに丸め、末尾の 0 を落とす。 */
export function decimal(value: number, digits: number): string {
  return String(Number(value.toFixed(digits)));
}

/** 割合を、小数点以下 2 桁までのパーセントにする。 */
export function percent(ratio: number): string {
  return `${decimal(ratio * 100, 2)}%`;
}

/** `whole` のうちの `part` を、パーセントにする。 */
export function share(part: number, whole: number): string {
  return percent(part / whole);
}
