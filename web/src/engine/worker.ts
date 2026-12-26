import init, { echo, parseSpec } from "../../wasm/slo_wasm.js";
import { type Call, parseCall } from "./parse";

const functions: Record<Call["name"], (request: string) => string> = {
  echo,
  parseSpec,
};

const ready = init();

onmessage = ({ data, ports }: MessageEvent<string>) => {
  ready
    .then(() => {
      const { name, request } = parseCall(data);
      ports[0]?.postMessage(functions[name](request));
    })
    .catch(reportError);
};
