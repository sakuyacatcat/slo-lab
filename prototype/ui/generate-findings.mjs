// 構想メモの Web の構成 (ピーク 450 req/s、App 3 台) で、冪等な書き込みと送信回数を変えた 6 通りの所見を、
// 実物の Wasm に作らせて書き出す。
// 先にリポジトリの直下で `make web/wasm/slo_wasm_bg.wasm` を走らせておく。
import { readFileSync, writeFileSync } from "node:fs";
import init, { assess } from "../../web/wasm/slo_wasm.js";

const here = (path) => new URL(path, import.meta.url);
await init({
  module_or_path: readFileSync(here("../../web/wasm/slo_wasm_bg.wasm")),
});
const base = JSON.parse(readFileSync(here("../../fixtures/spec/default-web/input.json"), "utf8"));
// 配置を選んだときの構成のままにする。既定の Web は、そのあとピーク 300 req/s、App 5 台に変わった (ADR-0031)。
base.workload.peak = 450;
base.stage.pool.replicas = 3;

const variants = {};
for (const idempotent of [true, false]) {
  for (const maxAttempts of [1, 2, 3]) {
    const spec = structuredClone(base);
    spec.stage.store.idempotent_effect = idempotent;
    spec.stage.delivery.max_attempts = maxAttempts;
    const response = JSON.parse(assess(JSON.stringify({ spec, seed: 1 })));
    if (response.kind !== "ok") {
      throw new Error(JSON.stringify(response));
    }
    variants[`${idempotent}-${maxAttempts}`] = response.value;
  }
}
writeFileSync(here("src/findings.json"), `${JSON.stringify({ spec: base, variants }, null, 1)}\n`);
