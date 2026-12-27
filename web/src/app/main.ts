import { assess, echo, parseSpec } from "../engine/client";
import type { AssessResponse } from "../generated/AssessResponse";
import type { EchoResponse } from "../generated/EchoResponse";
import type { SpecResponse } from "../generated/SpecResponse";

const output = document.createElement("output");
document.body.append(output);

// 共有された Spec は URL の # の後ろにある。# の後ろはサーバーに送られない。
const hash = new URLSearchParams(location.hash.slice(1));
const spec = hash.get("spec");
const seed = hash.get("seed");

/** seed もあれば、検証を通った Spec の所見を返す。 */
async function respond(spec: string): Promise<SpecResponse | AssessResponse> {
  const parsed = await parseSpec(spec);
  if (seed === null || parsed.kind === "err") {
    return parsed;
  }
  return assess({ spec: parsed.value, seed: Number(seed) });
}

const response: Promise<EchoResponse | SpecResponse | AssessResponse> =
  spec === null ? echo({ text: '往復 "echo" 🔁', count: 3 }) : respond(spec);

response.then(
  (value) => {
    output.textContent = JSON.stringify(value);
  },
  (error: unknown) => {
    output.textContent = String(error);
  },
);
