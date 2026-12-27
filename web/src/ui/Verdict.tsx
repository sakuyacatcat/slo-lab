import StatusIndicator from "@cloudscape-design/components/status-indicator";
import { type Status, verdictStatus } from "../domain/text";
import type { SceneVerdict } from "../generated/SceneVerdict";
import type { Verdict as FindingVerdict } from "../generated/Verdict";

export function StatusLine({ status, label }: Status) {
  return <StatusIndicator type={status}>{label}</StatusIndicator>;
}

export function Verdict({
  verdict,
}: {
  readonly verdict: FindingVerdict | SceneVerdict;
}) {
  return <StatusLine {...verdictStatus(verdict)} />;
}
