declare const URL: new (path: string, base: ImportMeta) => object;

export const engine = new URL("../engine/target.ts", import.meta);
