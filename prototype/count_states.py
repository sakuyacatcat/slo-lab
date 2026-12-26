"""Count the states the checker visits, for issue #14 and ADR-0022.

Uses the kernel in model_shape.py. One Item, as the design's checker does.
A configuration stops at CAP states or SECONDS seconds, and is then marked "capped".

Run: python3 prototype/count_states.py [CAP] [SECONDS]
"""

import sys
import time
from collections import deque

import model_shape as m

CAP = int(sys.argv[1]) if len(sys.argv) > 1 else 1_500_000
SECONDS = float(sys.argv[2]) if len(sys.argv) > 2 else 40.0

COLUMNS = ("attempts", "replicas", "crashes", "store_fails", "replication", "idempotent", "ack")
BASE = dict(attempts=2, replicas=3, crashes=1, store_fails=0, replication="sync", idempotent=True, ack="after_effect")
ONE_AT_A_TIME = (
    [BASE]
    + [{**BASE, "attempts": a} for a in (1, 3, 4, 5, 6)]
    + [{**BASE, "replicas": r} for r in (1, 2, 4, 5)]
    + [{**BASE, "crashes": c} for c in (0, 2, 3)]
    + [{**BASE, "store_fails": f} for f in (1, 2)]
    + [{**BASE, "replication": r} for r in ("none", "async")]
    + [{**BASE, "idempotent": False}, {**BASE, "ack": "before_effect"}]
)
# Every setting at its heaviest: each processor may crash, two Store failures, async replication, no idempotency.
HEAVY = dict(store_fails=2, replication="async", idempotent=False, ack="after_effect")
TOGETHER = [
    {**HEAVY, "attempts": a, "replicas": r, "crashes": r}
    for a, r in [(2, 2), (3, 3), (4, 4), (5, 5), (6, 6), (7, 7), (5, 3), (8, 3), (10, 3), (3, 5), (3, 8), (3, 10),
                 (2, 10), (2, 20)]
]


def count(stage, crashes, store_fails, spurious):
    """The same breadth-first search as explore(), keeping only the keys of visited states."""
    init = m.State(stage, crashes, store_fails)
    seen = {init.key()}
    queue = deque([init])
    start = time.time()
    while queue:
        s = queue.popleft()
        for act in m.enabled(stage, s, range(1), spurious):
            t = s.clone()
            m.apply(stage, t, act)
            k = t.key()
            if k not in seen:
                seen.add(k)
                queue.append(t)
        if len(seen) > CAP or time.time() - start > SECONDS:
            return f"{len(seen):,} capped ({time.time() - start:.1f}s)"
    return f"{len(seen):,} ({time.time() - start:.1f}s)"


def main():
    for title, configs in (("one setting at a time", ONE_AT_A_TIME), ("every setting at its heaviest", TOGETHER)):
        print(f"== {title}\n{' '.join(COLUMNS)} | spurious | timely")
        for c in configs:
            stage = m.tweak(m.WEB, max_attempts=c["attempts"], replicas=c["replicas"], replication=c["replication"],
                            idempotent=c["idempotent"], ack=c["ack"])
            cells = [count(stage, c["crashes"], c["store_fails"], spurious) for spurious in (True, False)]
            print(*(c[k] for k in COLUMNS), "|", " | ".join(cells), flush=True)


if __name__ == "__main__":
    main()
