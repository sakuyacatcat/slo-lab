import init, { echo } from "../../wasm/slo_wasm.js";

const ready = init();

onmessage = ({ data, ports }: MessageEvent<string>) => {
  ready
    .then(() => {
      ports[0]?.postMessage(echo(data));
    })
    .catch(reportError);
};
