import { echo, parseSpec } from "../engine/client";
import type { EchoResponse } from "../generated/EchoResponse";
import type { SpecResponse } from "../generated/SpecResponse";

const output = document.createElement("output");
document.body.append(output);

// 共有された Spec は URL の # の後ろにある。# の後ろはサーバーに送られない。
const spec = new URLSearchParams(location.hash.slice(1)).get("spec");
const response: Promise<EchoResponse | SpecResponse> =
  spec === null ? echo({ text: '往復 "echo" 🔁', count: 3 }) : parseSpec(spec);

response.then(
  (value) => {
    output.textContent = JSON.stringify(value);
  },
  (error: unknown) => {
    output.textContent = String(error);
  },
);
