import type { EchoRequest } from "../generated/EchoRequest";
import type { EchoResponse } from "../generated/EchoResponse";
import { parseEchoResponse } from "./parse";

const worker = new Worker(new URL("./worker.ts", import.meta.url), {
  type: "module",
});

const failure = new Promise<never>((_, reject) => {
  worker.onerror = (event) => {
    reject(new Error("エンジンの Worker が止まった", { cause: event }));
  };
});

function call(request: string): Promise<string> {
  const { port1, port2 } = new MessageChannel();
  const reply = new Promise<string>((resolve) => {
    port1.onmessage = ({ data }: MessageEvent<string>) => {
      resolve(data);
      port1.close();
    };
  });
  worker.postMessage(request, [port2]);
  return Promise.race([reply, failure]);
}

export async function echo(request: EchoRequest): Promise<EchoResponse> {
  return parseEchoResponse(await call(JSON.stringify(request)));
}
