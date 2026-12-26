import type { EchoResponse } from "../generated/EchoResponse";

export function parseEchoResponse(json: string): EchoResponse {
  return JSON.parse(json) as EchoResponse;
}
