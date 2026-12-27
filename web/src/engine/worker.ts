import init, {
  assess,
  batchSpec,
  check,
  defaultBatchSpec,
  defaultWebSpec,
  echo,
  parseSpec,
  simulate,
} from "../../wasm/slo_wasm.js";
import { type Call, parseCall } from "./parse";

const functions: Record<Call["name"], (request: string) => string> = {
  echo,
  parseSpec,
  // 引数を取らない。依頼の中身は読まない。
  defaultWebSpec: () => defaultWebSpec(),
  batchSpec,
  defaultBatchSpec: () => defaultBatchSpec(),
  check,
  simulate,
  assess,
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
