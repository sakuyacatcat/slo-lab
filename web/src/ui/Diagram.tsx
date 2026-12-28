import Box from "@cloudscape-design/components/box";
import type { ReactNode } from "react";
import { clock, count, decimal } from "../domain/number";
import type { Spec } from "../generated/Spec";
import type { StoreNodes } from "../generated/StoreNodes";

const WIDTH = 260;
const BOX = { x: 12, width: 116 };
const CENTER = BOX.x + BOX.width / 2;
const LABEL_X = CENTER + 10;

function Node({
  y,
  height,
  lines,
  stacked = false,
}: {
  readonly y: number;
  readonly height: number;
  readonly lines: readonly string[];
  /** 同じものが何台もあることを、後ろに重ねた枠で示す。 */
  readonly stacked?: boolean;
}) {
  const first = y + height / 2 + 4 - (lines.length - 1) * 8;
  return (
    <g>
      {stacked &&
        [8, 4].map((offset) => (
          <rect
            key={offset}
            x={BOX.x + offset}
            y={y - offset}
            width={BOX.width}
            height={height}
            rx="4"
            fill="none"
            stroke="currentColor"
            strokeOpacity="0.45"
          />
        ))}
      <rect
        x={BOX.x}
        y={y}
        width={BOX.width}
        height={height}
        rx="4"
        fill="Canvas"
        stroke="currentColor"
      />
      {lines.map((line, index) => (
        <text
          key={line}
          x={CENTER}
          y={first + index * 16}
          textAnchor="middle"
          fontSize={index === 0 ? 13 : 11}
          fill="currentColor"
        >
          {line}
        </text>
      ))}
    </g>
  );
}

/** 上の枠から下の枠への矢印と、その横の説明。 */
function Flow({
  from,
  to,
  children,
}: {
  readonly from: number;
  readonly to: number;
  readonly children: readonly string[];
}) {
  const middle = (from + to) / 2;
  const first = middle + 4 - (children.length - 1) * 8;
  return (
    <g>
      <line
        x1={CENTER}
        y1={from}
        x2={CENTER}
        y2={to - 2}
        stroke="currentColor"
        markerEnd="url(#diagram-arrow)"
      />
      {children.map((line, index) => (
        <text
          key={line}
          x={LABEL_X}
          y={first + index * 16}
          fontSize="11"
          fill="currentColor"
        >
          {line}
        </text>
      ))}
    </g>
  );
}

function replicationLines(
  nodes: Extract<StoreNodes, { kind: "standby" }>,
): readonly string[] {
  switch (nodes.replication.kind) {
    case "sync":
      return ["同期複製"];
    case "async":
      return ["非同期複製", `遅れ ${decimal(nodes.replication.lag, 3)} 秒`];
  }
}

function Figure({
  height,
  caption,
  children,
}: {
  readonly height: number;
  readonly caption: string;
  readonly children: ReactNode;
}) {
  return (
    <figure style={{ margin: 0 }}>
      <svg
        viewBox={`0 0 ${count(WIDTH)} ${String(height)}`}
        role="img"
        aria-label={caption}
        style={{ maxWidth: "100%", height: "auto", display: "block" }}
      >
        <defs>
          <marker
            id="diagram-arrow"
            markerWidth="8"
            markerHeight="8"
            refX="7"
            refY="4"
            orient="auto"
          >
            <polygon points="0 0, 8 4, 0 8" fill="currentColor" />
          </marker>
        </defs>
        {children}
      </svg>
      <figcaption>
        <Box variant="small">{caption}</Box>
      </figcaption>
    </figure>
  );
}

/** Web テンプレートの形の構成。request が client から DB まで流れる順に、上から並べる。 */
function WebDiagram({ spec }: { readonly spec: Spec }) {
  const { delivery, pool, store } = spec.stage;
  const { workload } = spec;
  if (workload.kind !== "open" || delivery.redelivery.kind !== "clientRetry") {
    return null;
  }
  const { nodes } = store;
  const attempts =
    delivery.max_attempts === 1
      ? ["再送なし"]
      : [
          `送信は ${count(delivery.max_attempts)} 回まで`,
          `timeout ${decimal(delivery.redelivery.timeout, 3)} 秒`,
        ];
  const apps = `${count(pool.replicas)} 台の App`;
  const caption = `いまの構成。request は client から LB を通って ${apps} に届き、App が DB に書き込む。`;
  return (
    <Figure height={nodes.kind === "standby" ? 476 : 360} caption={caption}>
      <Node y={8} height={32} lines={["client"]} />
      <Flow from={40} to={124}>
        {[
          `通常 ${decimal(workload.normal, 3)} 件/秒`,
          `ピーク ${decimal(workload.peak, 3)} 件/秒`,
          ...attempts,
        ]}
      </Flow>
      <Node y={124} height={32} lines={["LB"]} />
      <Flow from={156} to={200}>
        {[]}
      </Flow>
      <Node
        y={200}
        height={60}
        stacked={pool.replicas > 1}
        lines={[
          `App × ${count(pool.replicas)}`,
          `同時 ${count(pool.concurrency)} 件`,
          pool.service.kind === "exponential"
            ? `平均 ${decimal(pool.service.mean * 1000, 3)} ms`
            : `1 件 ${decimal(pool.service.time * 1000, 3)} ms`,
        ]}
      />
      <Flow from={260} to={308}>
        {[
          store.idempotent_effect ? "書き込みは冪等" : "書き込みは冪等でない",
          ...(delivery.ack.kind === "beforeEffect"
            ? ["response は書き込みの前"]
            : []),
        ]}
      </Flow>
      <Node
        y={308}
        height={44}
        lines={["DB", nodes.kind === "standby" ? "応答中" : "1 台だけ"]}
      />
      {nodes.kind === "standby" && (
        <>
          <Flow from={352} to={424}>
            {[
              ...replicationLines(nodes),
              `failover ${decimal(nodes.failover, 3)} 秒`,
            ]}
          </Flow>
          <Node y={424} height={44} lines={["DB", "待機"]} />
        </>
      )}
    </Figure>
  );
}

/** batch テンプレートの形の構成。Item が Queue から Storage まで流れる順に、上から並べる。 */
function BatchDiagram({ spec }: { readonly spec: Spec }) {
  const { delivery, pool, store } = spec.stage;
  const { workload } = spec;
  if (
    workload.kind !== "backlog" ||
    delivery.redelivery.kind !== "visibility"
  ) {
    return null;
  }
  const [deadline] = spec.slos.flatMap((slo) =>
    slo.kind === "completion" ? [`期限 ${clock(slo.deadline)}`] : [],
  );
  const attempts =
    delivery.max_attempts === 1
      ? ["再配信なし"]
      : [
          `配信は ${count(delivery.max_attempts)} 回まで`,
          `再配信まで ${decimal(delivery.redelivery.timeout, 1)} 秒`,
        ];
  const workers = `${count(pool.replicas)} 台の Worker`;
  const caption = `いまの構成。Queue にある ${count(workload.items)} 個の Item を ${workers} が取り出し、Storage に書き込む。`;
  return (
    <Figure height={352} caption={caption}>
      <Node
        y={8}
        height={44}
        lines={["Queue", `${count(workload.items)} Item`]}
      />
      <Flow from={52} to={152}>
        {[
          `開始 ${clock(workload.start)}`,
          ...(deadline === undefined ? [] : [deadline]),
          ...attempts,
        ]}
      </Flow>
      <Node
        y={152}
        height={60}
        stacked={pool.replicas > 1}
        lines={[
          `Worker × ${count(pool.replicas)}`,
          `同時 ${count(pool.concurrency)} Item`,
          pool.service.kind === "exponential"
            ? `平均 ${decimal(pool.service.mean, 1)} 秒`
            : `1 Item ${decimal(pool.service.time, 1)} 秒`,
        ]}
      />
      <Flow from={212} to={300}>
        {[
          store.idempotent_effect ? "書き込みは冪等" : "書き込みは冪等でない",
          ...(delivery.ack.kind === "beforeEffect"
            ? ["ack は書き込みの前"]
            : []),
        ]}
      </Flow>
      <Node y={300} height={44} lines={["Storage"]} />
    </Figure>
  );
}

/**
 * いまの構成の図。
 *
 * Web テンプレートか batch テンプレートの形の `Spec` だけを描く。ほかの形なら何も描かない。
 */
export function Diagram({ spec }: { readonly spec: Spec }) {
  switch (spec.workload.kind) {
    case "open":
      return <WebDiagram spec={spec} />;
    case "backlog":
      return <BatchDiagram spec={spec} />;
  }
}
