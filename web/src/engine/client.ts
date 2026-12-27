import type { AssessRequest } from "../generated/AssessRequest";
import type { AssessResponse } from "../generated/AssessResponse";
import type { BatchResponse } from "../generated/BatchResponse";
import type { CheckResponse } from "../generated/CheckResponse";
import type { EchoRequest } from "../generated/EchoRequest";
import type { EchoResponse } from "../generated/EchoResponse";
import type { SimulateRequest } from "../generated/SimulateRequest";
import type { SimulateResponse } from "../generated/SimulateResponse";
import type { Spec } from "../generated/Spec";
import type { SpecResponse } from "../generated/SpecResponse";
import {
  type Call,
  parseAssessResponse,
  parseBatchResponse,
  parseCheckResponse,
  parseEchoResponse,
  parseSimulateResponse,
  parseSpecResponse,
} from "./parse";

const worker = new Worker(new URL("./worker.ts", import.meta.url), {
  type: "module",
});

const failure = new Promise<never>((_, reject) => {
  worker.onerror = (event) => {
    reject(new Error("エンジンの Worker が止まった", { cause: event }));
  };
});

function send(call: Call): Promise<string> {
  const { port1, port2 } = new MessageChannel();
  const reply = new Promise<string>((resolve) => {
    port1.onmessage = ({ data }: MessageEvent<string>) => {
      resolve(data);
      port1.close();
    };
  });
  worker.postMessage(JSON.stringify(call), [port2]);
  return Promise.race([reply, failure]);
}

export async function echo(request: EchoRequest): Promise<EchoResponse> {
  return parseEchoResponse(
    await send({ name: "echo", request: JSON.stringify(request) }),
  );
}

/** `json` は、URL から来た文字列のように、中身の分からないものでよい。 */
export async function parseSpec(json: string): Promise<SpecResponse> {
  return parseSpecResponse(await send({ name: "parseSpec", request: json }));
}

/** 画面を開いた直後に出す Web の構成。 */
export async function defaultWebSpec(): Promise<SpecResponse> {
  return parseSpecResponse(await send({ name: "defaultWebSpec", request: "" }));
}

/**
 * batch テンプレートの入力から構成を作る。応答は、読んだ入力と、作った構成を持つ。
 *
 * `json` は、URL から来た文字列のように、中身の分からないものでよい。
 */
export async function batchSpec(json: string): Promise<BatchResponse> {
  return parseBatchResponse(await send({ name: "batchSpec", request: json }));
}

/** 画面で batch を選んだ直後に出す入力と、その構成。 */
export async function defaultBatchSpec(): Promise<BatchResponse> {
  return parseBatchResponse(
    await send({ name: "defaultBatchSpec", request: "" }),
  );
}

export async function check(spec: Spec): Promise<CheckResponse> {
  return parseCheckResponse(
    await send({ name: "check", request: JSON.stringify(spec) }),
  );
}

/** 結果は、`request.spec` の `scenarios` と同じ順に並ぶ。 */
export async function simulate(
  request: SimulateRequest,
): Promise<SimulateResponse> {
  return parseSimulateResponse(
    await send({ name: "simulate", request: JSON.stringify(request) }),
  );
}

/** 所見は、3 つの性質、処理能力、`request.spec` の `slos` の順に並ぶ。 */
export async function assess(request: AssessRequest): Promise<AssessResponse> {
  return parseAssessResponse(
    await send({ name: "assess", request: JSON.stringify(request) }),
  );
}
