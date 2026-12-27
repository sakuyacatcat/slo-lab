import Box from "@cloudscape-design/components/box";

const APP = { width: 76, gap: 12, top: 176, height: 44 };
const CENTER = 150;

function Node({ x, y, width, height, lines }) {
  const first = y + height / 2 + 4 - (lines.length - 1) * 8;
  return (
    <g>
      <rect x={x} y={y} width={width} height={height} rx="4" fill="none" stroke="currentColor" />
      {lines.map((line, index) => (
        <text
          key={line}
          x={x + width / 2}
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

function Arrow({ from, to }) {
  return (
    <line
      x1={from[0]}
      y1={from[1]}
      x2={to[0]}
      y2={to[1] - 2}
      stroke="currentColor"
      markerEnd="url(#diagram-arrow)"
    />
  );
}

function Label({ x, y, anchor = "start", children }) {
  return (
    <text x={x} y={y} textAnchor={anchor} fontSize="11" fill="currentColor">
      {children}
    </text>
  );
}

/** いまの構成の図。動かした対策は、矢印の横の文に出る。 */
export function Diagram({ spec, countermeasures }) {
  const { pool, delivery, store } = spec.stage;
  const { normal, peak } = spec.workload;
  const span = pool.replicas * APP.width + (pool.replicas - 1) * APP.gap;
  const apps = Array.from({ length: pool.replicas }, (_, index) => ({
    index,
    x: CENTER - span / 2 + index * (APP.width + APP.gap),
  }));
  const attempts =
    countermeasures.maxAttempts === 1
      ? "再送なし"
      : `送信は ${countermeasures.maxAttempts} 回まで、timeout ${delivery.redelivery.timeout} 秒`;
  const write = countermeasures.idempotent ? "書き込みは冪等" : "書き込みは冪等でない";
  const caption = `いまの構成。request は client から LB を通って ${pool.replicas} 台の App に届き、App が DB に書き込む。`;
  return (
    <Box>
      <figure style={{ margin: 0 }}>
        <svg
          viewBox="0 0 400 350"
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

          <Node x={CENTER - 50} y={8} width={100} height={32} lines={["client"]} />
          <Arrow from={[CENTER, 40]} to={[CENTER, 92]} />
          <Label x={CENTER + 12} y={60}>
            通常 {normal}、ピーク {peak} 件/秒
          </Label>
          <Label x={CENTER + 12} y={76}>
            {attempts}
          </Label>

          <Node x={CENTER - 40} y={92} width={80} height={32} lines={["LB"]} />
          {apps.map(({ index, x }) => (
            <g key={index}>
              <Arrow from={[CENTER, 124]} to={[x + APP.width / 2, APP.top]} />
              <Node
                x={x}
                y={APP.top}
                width={APP.width}
                height={APP.height}
                lines={[`App ${index}`, `同時 ${pool.concurrency} 件`]}
              />
              <Arrow from={[x + APP.width / 2, APP.top + APP.height]} to={[130, 276]} />
            </g>
          ))}
          <Label x={CENTER + span / 2 + 8} y={APP.top + 26}>
            1 件 {pool.service.mean * 1000} ms
          </Label>
          <Label x={212} y={258}>
            {write}
          </Label>

          <Node x={70} y={276} width={120} height={44} lines={["DB", "応答中"]} />
          <Arrow from={[190, 298]} to={[252, 300]} />
          <Label x={220} y={290} anchor="middle">
            同期複製
          </Label>
          <Node x={250} y={276} width={120} height={44} lines={["DB", "待機"]} />
          <Label x={310} y={338} anchor="middle">
            failover {store.nodes.failover} 秒
          </Label>
        </svg>
        <figcaption>
          <Box variant="small">{caption}</Box>
        </figcaption>
      </figure>
    </Box>
  );
}
