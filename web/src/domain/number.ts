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

/**
 * 入力欄の数を `divisor` で割る。割り算の端数を落とす。
 *
 * 99.9 を 100 で割ると 0.9990000000000001 になる。欄に書いた数と違う数を、エンジンに渡さない。
 */
export function dividedBy(value: number, divisor: number): number {
  return Number((value / divisor).toFixed(12));
}

/** 割合を、小数点以下 2 桁までのパーセントにする。 */
export function percent(ratio: number): string {
  return `${decimal(ratio * 100, 2)}%`;
}

/** `whole` のうちの `part` を、パーセントにする。 */
export function share(part: number, whole: number): string {
  return percent(part / whole);
}

function twoDigits(value: number): string {
  return String(value).padStart(2, "0");
}

/**
 * 0 時から数えた秒数を、時刻にする。秒が 0 なら `05:02`、そうでなければ `05:02:13`。
 *
 * 1 秒に満たない端数は切り捨てる。24 時間を超えたら、時の数をそのまま大きくする。
 */
export function clock(seconds: number): string {
  const whole = Math.floor(seconds);
  const hours = Math.floor(whole / 3600);
  const minutes = Math.floor((whole % 3600) / 60);
  const rest = whole % 60;
  const time = `${twoDigits(hours)}:${twoDigits(minutes)}`;
  return rest === 0 ? time : `${time}:${twoDigits(rest)}`;
}

/** `clock` の形の文字列を、0 時から数えた秒数にする。`5:02` や `05:02:13` を読む。読めなければ `undefined`。 */
export function secondsOfClock(written: string): number | undefined {
  const match = /^(\d{1,4}):([0-5]\d)(?::([0-5]\d))?$/.exec(written.trim());
  if (match === null) {
    return undefined;
  }
  const [, hours, minutes, seconds] = match;
  return Number(hours) * 3600 + Number(minutes) * 60 + Number(seconds ?? "0");
}
