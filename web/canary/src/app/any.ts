export const explicitAny = (x: any) => typeof x;
export const assignment: string = JSON.parse("0");
export const argument = Number.parseInt(JSON.parse("0"));
export const memberAccess = typeof JSON.parse("0").x;
export const returned = (): string => JSON.parse("0");
export function call() {
  JSON.parse("0")();
}
