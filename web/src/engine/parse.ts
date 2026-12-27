import type { AssessResponse } from "../generated/AssessResponse";
import type { BatchResponse } from "../generated/BatchResponse";
import type { CheckResponse } from "../generated/CheckResponse";
import type { SimulateResponse } from "../generated/SimulateResponse";
import type { SpecResponse } from "../generated/SpecResponse";

/** Worker への依頼。`name` は Wasm の関数の名前、`request` はそれに渡す JSON。 */
export type Call = {
  readonly name:
    | "parseSpec"
    | "defaultWebSpec"
    | "batchSpec"
    | "defaultBatchSpec"
    | "check"
    | "simulate"
    | "assess";
  readonly request: string;
};

export function parseCall(json: string): Call {
  return JSON.parse(json) as Call;
}

export function parseSpecResponse(json: string): SpecResponse {
  return JSON.parse(json) as SpecResponse;
}

export function parseBatchResponse(json: string): BatchResponse {
  return JSON.parse(json) as BatchResponse;
}

export function parseCheckResponse(json: string): CheckResponse {
  return JSON.parse(json) as CheckResponse;
}

export function parseSimulateResponse(json: string): SimulateResponse {
  return JSON.parse(json) as SimulateResponse;
}

export function parseAssessResponse(json: string): AssessResponse {
  return JSON.parse(json) as AssessResponse;
}
