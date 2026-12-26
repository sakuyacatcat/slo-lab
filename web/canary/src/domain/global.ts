export const now = () => globalThis.Date.now();
export function run() {
  eval("Date.now()");
}
