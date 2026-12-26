import { fc } from "@fast-check/vitest";

// 既定の seed は固定する。定期実行 (make scheduled-pbt) だけが環境変数で変える (ADR-0005)。
fc.configureGlobal({
  seed: Number(import.meta.env.VITE_FC_SEED ?? 20261225),
  numRuns: Number(import.meta.env.VITE_FC_NUM_RUNS ?? 100),
});
