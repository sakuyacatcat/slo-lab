#!/usr/bin/env python3
"""THROWAWAY prototype for docs/design.md. This is not the engine.

Second version, after the adversarial review of 2026-12-25. It exists to
show by a run that the revised model answers the seven defect families
the review found, and still reproduces the concept memo's numbers.

Run: python3 prototype/model_shape.py        (about two minutes)
     python3 prototype/model_shape.py quick  (skips the long incident runs)
"""
from __future__ import annotations

import heapq
import math
import random
import sys
from collections import deque
from dataclasses import dataclass, replace

# ---------------------------------------------------------------- spec


@dataclass(frozen=True)
class Delivery:
    max_attempts: int  # 1 means no retry
    timeout_s: float
    timeout_clock: str  # "from_send" (client, LB) | "from_start" (queue visibility)
    ack: str  # "after_effect" | "before_effect"


@dataclass(frozen=True)
class Pool:
    replicas: int
    concurrency: int
    service_s: float
    service_dist: str  # "exp" | "det"
    # With ack after effect: the share of the service time that passes before output reaches the Store.
    # 0 is a writer whose output appears as it works. 1 is a commit at the very end.
    # With ack before effect this is not read: the effect counts when the work completes.
    effect_point: float = 1.0


@dataclass(frozen=True)
class Store:
    replication: str  # "none" (1 node) | "sync" | "async" (2 nodes)
    idempotent: bool
    failover_s: float = 0.0
    replication_lag_s: float = 0.0


@dataclass(frozen=True)
class Stage:
    delivery: Delivery
    pool: Pool
    store: Store


# -------------------------------------------------------------- kernel
# One transition relation. The checker enumerates it. The simulator
# schedules it in time. Neither driver changes protocol state directly.

ITEM, PROC, EFFECTED, ACK_SENT = 0, 1, 2, 3
FAULTS = ("crash", "store_fail")


class State:
    def __init__(self, stage, crash_budget, store_fail_budget):
        self.attempts = {}  # item -> attempts started
        self.outcome = {}  # item -> "ok" | "abandoned"; absent means pending. First one wins.
        self.live = {}  # attempt id -> [item, proc or None, effected, ack_sent]
        self.next_id = 0
        self.primary = {}  # item -> effect count on the serving Store node
        self.replica = {}
        self.up = [True] * stage.pool.replicas
        self.copies = 1 if stage.store.replication == "none" else 2  # Store nodes still alive
        self.store_available = True
        self.crash_budget = crash_budget
        self.store_fail_budget = store_fail_budget

    def clone(self):
        t = State.__new__(State)
        t.attempts = dict(self.attempts)
        t.outcome = dict(self.outcome)
        t.live = {a: list(v) for a, v in self.live.items()}
        t.next_id = self.next_id
        t.primary = dict(self.primary)
        t.replica = dict(self.replica)
        t.up = list(self.up)
        t.copies = self.copies
        t.store_available = self.store_available
        t.crash_budget = self.crash_budget
        t.store_fail_budget = self.store_fail_budget
        return t

    def key(self):
        return (
            tuple(sorted(self.attempts.items())),
            tuple(sorted(self.outcome.items())),
            tuple(sorted((i, -1 if p is None else p, e, k) for i, p, e, k in self.live.values())),
            tuple(sorted(self.primary.items())),
            tuple(sorted(self.replica.items())),
            tuple(self.up),
            self.copies,
            self.store_available,
            self.crash_budget,
            self.store_fail_budget,
        )


def _no_live_attempt(s, i):
    return all(v[ITEM] != i for v in s.live.values())


def guard(stage, s, act, spurious_timeouts):
    """spurious_timeouts=True: a timeout may fire while the attempt is alive.
    False ("timely"): the dispatcher acts only once every attempt of the Item is gone."""
    kind = act[0]
    if kind == "dispatch":
        i = act[1]
        n = s.attempts.get(i, 0)
        if i in s.outcome or n >= stage.delivery.max_attempts:
            return False
        return n == 0 or spurious_timeouts or _no_live_attempt(s, i)
    if kind == "give_up":
        i = act[1]
        if i in s.outcome or s.attempts.get(i, 0) < stage.delivery.max_attempts:
            return False
        return spurious_timeouts or _no_live_attempt(s, i)
    if kind == "start":
        return s.live[act[1]][PROC] is None and s.up[act[2]]
    if kind == "effect":
        v = s.live[act[1]]
        early_ack = stage.delivery.ack == "before_effect"
        return v[PROC] is not None and not v[EFFECTED] and s.store_available and (v[ACK_SENT] or not early_ack)
    if kind == "ack":
        v = s.live[act[1]]
        early_ack = stage.delivery.ack == "before_effect"
        return v[PROC] is not None and not v[ACK_SENT] and (v[EFFECTED] or early_ack)
    if kind == "crash":
        return s.crash_budget > 0 and s.up[act[1]]
    if kind == "replicate":
        i = act[1]
        return stage.store.replication == "async" and s.copies == 2 and s.replica.get(i, 0) < s.primary.get(i, 0)
    if kind == "store_fail":
        return s.store_fail_budget > 0 and s.copies > 0 and s.store_available
    if kind == "store_recover":
        return not s.store_available and s.copies > 0
    raise ValueError(act)


def apply(stage, s, act):
    kind = act[0]
    if kind == "dispatch":
        i = act[1]
        s.attempts[i] = s.attempts.get(i, 0) + 1
        a = s.next_id
        s.next_id += 1
        s.live[a] = [i, None, False, False]
        return a
    if kind == "give_up":
        s.outcome[act[1]] = "abandoned"
    elif kind == "start":
        s.live[act[1]][PROC] = act[2]
    elif kind == "effect":
        v = s.live[act[1]]
        i = v[ITEM]
        if not (stage.store.idempotent and s.primary.get(i, 0) >= 1):
            s.primary[i] = s.primary.get(i, 0) + 1
        if stage.store.replication == "sync" and s.copies == 2:
            s.replica[i] = s.primary[i]
        v[EFFECTED] = True
    elif kind == "ack":
        v = s.live[act[1]]
        v[ACK_SENT] = True
        s.outcome.setdefault(v[ITEM], "ok")  # an ack after the sender gave up changes nothing
    elif kind == "crash":
        p = act[1]
        s.up[p] = False
        s.crash_budget -= 1
        for a in [a for a, v in s.live.items() if v[PROC] == p]:
            del s.live[a]
    elif kind == "replicate":
        s.replica[act[1]] = s.primary[act[1]]
    elif kind == "store_fail":  # the serving node is gone for good
        s.store_fail_budget -= 1
        s.copies -= 1
        s.store_available = False
        s.primary = dict(s.replica) if s.copies > 0 else {}
        s.replica = {}
    elif kind == "store_recover":  # the standby has taken over
        s.store_available = True
    if kind in ("effect", "ack"):
        v = s.live[act[1]]
        if v[EFFECTED] and v[ACK_SENT]:
            del s.live[act[1]]
    return None


def enabled(stage, s, items, spurious_timeouts):
    cands = [(k, i) for i in items for k in ("dispatch", "give_up")]
    for a, v in s.live.items():
        if v[PROC] is None:
            cands += [("start", a, p) for p in range(len(s.up))]
        else:
            cands += [("effect", a), ("ack", a)]
    cands += [("crash", p) for p in range(len(s.up))]
    cands += [("replicate", i) for i in s.primary]
    cands += [("store_fail",), ("store_recover",)]
    return [c for c in cands if guard(stage, s, c, spurious_timeouts)]


# Properties. The simulator and the checker read the same predicates.


def succeeded(s):
    return [i for i, o in s.outcome.items() if o == "ok"]


def no_duplicate_effect(s):
    return all(c <= 1 for c in s.primary.values())


def no_lost_acked_work(s):
    """Every Item the sender was told succeeded either has its effect on the
    serving Store node, or still has a live attempt that has not done its effect."""
    pending = {v[ITEM] for v in s.live.values() if not v[EFFECTED]}
    return all(s.primary.get(i, 0) >= 1 or i in pending for i in succeeded(s))


def all_done(s, items):
    return all(s.outcome.get(i) == "ok" and s.primary.get(i, 0) >= 1 for i in items)


SAFETY = [("no_duplicate_effect", no_duplicate_effect), ("no_lost_acked_work", no_lost_acked_work)]

# ------------------------------------------------------------- checker


def explore(stage, items, crashes, store_fails, spurious_timeouts):
    init = State(stage, crashes, store_fails)
    states, parent, edges = [init], [None], []
    seen = {init.key(): 0}
    queue = deque([0])
    while queue:
        n = queue.popleft()
        s = states[n]
        for act in enabled(stage, s, range(items), spurious_timeouts):
            t = s.clone()
            apply(stage, t, act)
            k = t.key()
            m = seen.get(k)
            if m is None:
                m = len(states)
                seen[k] = m
                states.append(t)
                parent.append((n, act))
                queue.append(m)
            edges.append((n, m, act[0] in FAULTS))
    return states, parent, edges


def trace(parent, n):
    out = []
    while parent[n] is not None:
        n, act = parent[n]
        out.append(act[0] + "(" + ",".join(map(str, act[1:])) + ")")
    return " > ".join(reversed(out))


def check(stage, items=1, crashes=1, store_fails=0):
    """Safety under spurious timeouts. Completability under timely ones."""
    result = {}
    states, parent, _ = explore(stage, items, crashes, store_fails, spurious_timeouts=True)
    result["states_safety"] = len(states)
    for name, pred in SAFETY:
        bad = next((n for n, s in enumerate(states) if not pred(s)), None)  # BFS order: shortest first
        result[name] = None if bad is None else trace(parent, bad)

    # AG EF done: from every state reachable WITH faults, done is reachable WITHOUT further faults.
    states, parent, edges = explore(stage, items, crashes, store_fails, spurious_timeouts=False)
    result["states_completable"] = len(states)
    rev = {}
    for a, b, is_fault in edges:
        if not is_fault:
            rev.setdefault(b, []).append(a)
    can = {n for n, s in enumerate(states) if all_done(s, range(items))}
    queue = deque(can)
    while queue:
        for a in rev.get(queue.popleft(), ()):
            if a not in can:
                can.add(a)
                queue.append(a)
    stuck = next((n for n in range(len(states)) if n not in can), None)
    result["always_completable"] = None if stuck is None else trace(parent, stuck)
    return result


# ----------------------------------------------------------- simulator


def simulate(stage, workload, faults=(), seed=1, latency_threshold_s=0.3):
    rng = random.Random(seed)
    d, pool, store = stage.delivery, stage.pool, stage.store
    s = State(stage, 10**9, 10**9)
    free = [pool.concurrency] * pool.replicas
    waiting = deque()
    running = {}  # attempt -> (proc, duration). The driver's view of occupied slots.
    blocked = []  # attempts whose effect waits for the Store
    arrive_t, ack_t = {}, {}
    spurious = 0
    events, seq = [], 0

    def at(t, kind, *payload):
        nonlocal seq
        seq += 1
        heapq.heappush(events, (t, seq, kind, payload))

    def step(act):
        assert guard(stage, s, act, True), act  # every sim step is a kernel step
        return apply(stage, s, act)

    def send(t, i):
        a = step(("dispatch", i))
        waiting.append(a)
        if d.timeout_clock == "from_send":
            at(t + d.timeout_s, "timeout", i, a)

    def do_ack(t, a):
        i = s.live[a][ITEM]
        fresh = i not in s.outcome
        step(("ack", a))
        if fresh:
            ack_t[i] = t

    def do_effect(t, a):
        i = s.live[a][ITEM]
        step(("effect", a))
        if store.replication == "async":
            at(t + store.replication_lag_s, "replicate", i)
        p, dur, eff_at = running[a]
        at(t + dur - eff_at, "finish", a)

    def pump(t):
        while waiting:
            p = max(range(len(free)), key=lambda q: free[q] if s.up[q] else -1)
            if not s.up[p] or free[p] == 0:
                return
            a = waiting.popleft()
            step(("start", a, p))
            free[p] -= 1
            dur = pool.service_s if pool.service_dist == "det" else rng.expovariate(1 / pool.service_s)
            eff_at = dur if d.ack == "before_effect" else pool.effect_point * dur
            running[a] = (p, dur, eff_at)
            if d.timeout_clock == "from_start":
                at(t + d.timeout_s, "timeout", s.live[a][ITEM], a)
            if d.ack == "before_effect":
                do_ack(t, a)
            at(t + eff_at, "effect_due", a)

    if workload[0] == "open":
        _, rate, duration = workload
        t, i = 0.0, 0
        while True:
            t += rng.expovariate(rate)
            if t >= duration:
                break
            at(t, "arrive", i)
            i += 1
    else:
        _, n, start = workload
        for i in range(n):
            at(start, "arrive", i)
    for t, kind, *payload in faults:
        at(t, kind, *payload)

    while events:
        t, _, kind, payload = heapq.heappop(events)
        if kind == "arrive":
            arrive_t[payload[0]] = t
            send(t, payload[0])
        elif kind == "timeout":
            i, a = payload
            if i not in s.outcome:
                if a in s.live:
                    spurious += 1  # the attempt was not lost; the timer was just shorter than the work
                if guard(stage, s, ("dispatch", i), True):
                    send(t, i)
                elif guard(stage, s, ("give_up", i), True):
                    step(("give_up", i))
        elif kind == "effect_due":
            a = payload[0]
            if a in running:  # otherwise the processor crashed under it
                if guard(stage, s, ("effect", a), True):
                    do_effect(t, a)
                else:
                    blocked.append(a)  # the Store is away; the attempt keeps its slot and waits
        elif kind == "finish":
            a = payload[0]
            if a in running:
                p = running.pop(a)[0]
                if a in s.live:
                    do_ack(t, a)
                free[p] += 1
        elif kind == "crash":
            p = payload[0]
            if guard(stage, s, ("crash", p), True):
                step(("crash", p))
                free[p] = 0
                for a in [a for a, v in running.items() if v[0] == p]:
                    del running[a]
        elif kind == "store_fail":
            if guard(stage, s, ("store_fail",), True):
                step(("store_fail",))
                if s.copies > 0:
                    at(t + store.failover_s, "store_recover")
        elif kind == "store_recover":
            step(("store_recover",))
            todo, blocked = blocked, []
            for a in todo:
                if a in running:
                    do_effect(t, a)
        elif kind == "replicate":
            if guard(stage, s, ("replicate", payload[0]), True):
                step(("replicate", payload[0]))
        pump(t)

    total = len(arrive_t)
    lat = sorted(ack_t[i] - arrive_t[i] for i in ack_t)
    abandoned = sum(1 for o in s.outcome.values() if o == "abandoned")
    by_s = {}
    for i, t in arrive_t.items():
        b = by_s.setdefault(int(t), [0, 0])
        b[0] += 1
        b[1] += s.outcome.get(i) != "ok"
    return {
        "total": total,
        "good": len(ack_t),  # read from the kernel: Items whose outcome is "ok"
        "success": len(ack_t) / total,
        "abandoned": abandoned,
        "unresolved": total - len(ack_t) - abandoned,
        "spurious_timeouts": spurious,
        "p50_ms": 1000 * lat[len(lat) // 2] if lat else None,
        "p99_ms": 1000 * lat[min(len(lat) - 1, int(len(lat) * 0.99))] if lat else None,
        "within_threshold": sum(1 for x in lat if x <= latency_threshold_s) / total,  # over ALL requests
        "completion_s": max(ack_t.values()) if len(ack_t) == total else None,
        "duplicates": sum(max(0, c - 1) for c in s.primary.values()),
        "lost": sum(1 for i in succeeded(s) if s.primary.get(i, 0) == 0),
        "safety_ok": all(pred(s) for _, pred in SAFETY),
        "kernel_all_done": all_done(s, arrive_t),
        "bad_by_s": by_s,
    }


# ------------------------------------------------------------ templates
# A template turns the user's words into a Stage. The engine never sees
# which template was used.

WEB = Stage(
    Delivery(max_attempts=2, timeout_s=1.0, timeout_clock="from_send", ack="after_effect"),
    Pool(replicas=3, concurrency=3, service_s=0.020, service_dist="exp", effect_point=0.8),  # 150 req/s per replica
    Store(replication="sync", idempotent=True, failover_s=30.0),
)


def batch(records=1_000_000, workers=3, records_per_s=30.0, checkpoint_records=1000, start_s=1800.0,
          visibility_timeout_s=None, max_attempts=5, idempotent=True, progressive_write=True):
    """checkpoint_records=None means no checkpoint: each worker's whole share is one Item.
    A checkpoint interval never reduces parallelism below the worker count."""
    per_worker = records / workers
    if checkpoint_records is None:
        items, item_records = workers, per_worker
    else:
        assert checkpoint_records <= per_worker, "checkpoint interval larger than one worker's share"
        items, item_records = math.ceil(records / checkpoint_records), checkpoint_records
    service = item_records / records_per_s
    timeout = max(120.0, 1.1 * service) if visibility_timeout_s is None else visibility_timeout_s
    stage = Stage(
        Delivery(max_attempts=max_attempts, timeout_s=timeout, timeout_clock="from_start", ack="after_effect"),
        Pool(replicas=workers, concurrency=1, service_s=service, service_dist="det",
             effect_point=0.0 if progressive_write else 1.0),
        Store(replication="sync", idempotent=idempotent),
    )
    return stage, ("backlog", items, start_s)


BATCH, BATCH_LOAD = batch()

_OWNER = {"max_attempts": "delivery", "timeout_s": "delivery", "timeout_clock": "delivery", "ack": "delivery",
          "replicas": "pool", "concurrency": "pool", "service_s": "pool", "service_dist": "pool",
          "effect_point": "pool", "replication": "store", "idempotent": "store", "failover_s": "store",
          "replication_lag_s": "store"}


def tweak(stage, **kw):
    parts = {"delivery": {}, "pool": {}, "store": {}}
    for k, v in kw.items():
        parts[_OWNER[k]][k] = v
    return Stage(replace(stage.delivery, **parts["delivery"]), replace(stage.pool, **parts["pool"]),
                 replace(stage.store, **parts["store"]))


# --------------------------------------------------------------- assess

_BASE = {}


def _baseline(stage, rate, horizon, seed):
    k = (stage, rate, horizon, seed)
    if k not in _BASE:
        _BASE[k] = simulate(stage, ("open", rate, horizon), seed=seed)
    return _BASE[k]


def incident_cost(stage, rate, fault, at=60.0, seed=1, quiet_s=30, horizons=(240, 600)):
    """Requests one incident costs, measured against the same run without the fault.
    The run is extended until the extra loss stays at zero for quiet_s seconds."""
    margin = stage.delivery.max_attempts * stage.delivery.timeout_s + 5
    for h in horizons:
        base = _baseline(stage, rate, h, seed)
        run = simulate(stage, ("open", rate, h), faults=[(at,) + fault], seed=seed)
        extra = [run["bad_by_s"].get(t, [0, 0])[1] - base["bad_by_s"].get(t, [0, 0])[1] for t in range(h)]
        baseline_bad = 1 - base["success"]
        for t in range(int(at), int(h - margin - quiet_s) + 1):
            if sum(extra[t:t + quiet_s]) <= 0:
                return {"recovered": True, "lost": max(0, sum(extra[:t])), "recovery_s": t - at,
                        "horizon": h, "baseline_bad": baseline_bad}
    return {"recovered": False, "lost_so_far": sum(extra), "horizon": h, "baseline_bad": baseline_bad}


def availability(stage, rate, fault, objective=0.9995, window_s=30 * 86400, **kw):
    """(verdict, answer, evidence). The answer is never a division result that can be infinite."""
    c = incident_cost(stage, rate, fault, **kw)
    budget = rate * window_s * (1 - objective)
    if c["baseline_bad"] > 1 - objective:
        return "NotMet", "障害なしで予算を超える", c
    if not c["recovered"]:
        return "NotMet", "回復しない", c
    if c["lost"] == 0:
        return "Met", "回数の上限なし", c
    n = int((budget - c["baseline_bad"] * rate * window_s) // c["lost"])
    return ("Met" if n >= 1 else "NotMet"), f"30 日に {n} 回まで", c


def crash_sweep(stage, workload, points=8, seed=1):
    """The same crash at evenly spaced times across the healthy run. Returns (healthy, runs)."""
    healthy = simulate(stage, workload, seed=seed)
    if healthy["completion_s"] is None:
        return healthy, []  # it does not even finish without a fault
    start, end = workload[2], healthy["completion_s"]
    times = [start + (end - start) * (k + 0.5) / points for k in range(points)]
    return healthy, [(t, simulate(stage, workload, faults=[(t, "crash", 0)], seed=seed)) for t in times]


def completes(stage, workload, deadline_s, crashes=1, **kw):
    """Completion needs both: the structure allows it, and no timed run abandons an Item."""
    chk = check(stage, crashes=crashes)["always_completable"]
    healthy, runs = crash_sweep(stage, workload, **kw)
    every = [healthy] + [r for _, r in runs]
    worst = None if any(r["completion_s"] is None for r in every) else max(r["completion_s"] for r in every)
    abandoned = sum(r["abandoned"] + r["unresolved"] for r in every)
    spurious = sum(r["spurious_timeouts"] for r in every)
    met = chk is None and worst is not None and worst <= deadline_s
    return {"verdict": "Met" if met else "NotMet", "checked": "Holds" if chk is None else chk,
            "healthy_s": healthy["completion_s"], "worst_s": worst, "abandoned": abandoned,
            "timely_assumption_broken": spurious, "duplicates": max(r["duplicates"] for r in every)}


def hms(sec):
    return "未完了" if sec is None else f"{int(sec // 3600)}時間{int(sec % 3600 // 60):02d}分"


# ----------------------------------------------------------------- main

PROPS = ["no_duplicate_effect", "no_lost_acked_work", "always_completable"]


def failed(r):
    return [p for p in PROPS if r[p] is not None]


def main(quick):
    print("== A. checker: verdict per countermeasure (1 Item, 2 replicas unless noted)")
    base = tweak(WEB, replicas=2)
    cases = [
        ("retry なし", tweak(base, max_attempts=1, idempotent=False), dict(crashes=1), ["always_completable"]),
        ("retry あり、冪等なし", tweak(base, idempotent=False), dict(crashes=1), ["no_duplicate_effect"]),
        ("retry あり、冪等あり", base, dict(crashes=1), []),
        ("replica 1 台", tweak(base, replicas=1), dict(crashes=1), ["always_completable"]),
        ("Store 1 台、Store 障害 1 回", tweak(base, replication="none"), dict(crashes=1, store_fails=1),
         ["no_lost_acked_work", "always_completable"]),
        ("Store 非同期複製、Store 障害 1 回", tweak(base, replication="async"), dict(crashes=1, store_fails=1),
         ["no_lost_acked_work", "always_completable"]),
        ("Store 同期複製、Store 障害 1 回", base, dict(crashes=1, store_fails=1), []),
        ("Store 同期複製、Store 障害 2 回", base, dict(crashes=1, store_fails=2),
         ["no_lost_acked_work", "always_completable"]),
        ("effect の前に ack", tweak(base, ack="before_effect"), dict(crashes=1),
         ["no_lost_acked_work", "always_completable"]),
    ]
    for label, stage, bounds, expect in cases:
        r = check(stage, **bounds)
        print(f"- {label}: states={r['states_safety']}/{r['states_completable']} 違反={failed(r) or 'なし'}")
        for p in failed(r):
            print(f"    {p}: {r[p]}")
        assert failed(r) == expect, (label, failed(r))
        assert failed(check(stage, items=2, **bounds)) == expect, "2 Items changed a verdict"
    print("  2 Items でも全ケース同じ判定")
    r = check(tweak(base, idempotent=False), crashes=1)
    states, parent, _ = explore(tweak(base, idempotent=False), 1, 1, 0, spurious_timeouts=False)
    dup = next(n for n, s in enumerate(states) if not no_duplicate_effect(s))
    print(f"  timely でも crash 1 回で二重書き込みは起きる: {trace(parent, dup)}")

    print("== B. [系統 1] Store の障害")
    r = simulate(tweak(WEB, replication="none", max_attempts=1), ("open", 200, 120), faults=[(60.0, "store_fail")])
    print(f"- Store 1 台が止まる: simulator は最後まで走る。成功率 {r['success']:.2%}, lost={r['lost']}, "
          f"safety_ok={r['safety_ok']}")
    assert not r["safety_ok"] and r["lost"] > 0 and 0.45 < r["success"] < 0.55

    print("== C. [系統 2] あきらめは kernel が持つ")
    r = simulate(tweak(WEB, max_attempts=1), ("open", 200, 180), faults=[(60.0, "store_fail")])
    print(f"- DB failover: simulator bad={r['total'] - r['good']}, kernel abandoned+unresolved="
          f"{r['abandoned'] + r['unresolved']}, kernel_all_done={r['kernel_all_done']}")
    assert r["total"] - r["good"] == r["abandoned"] + r["unresolved"] and not r["kernel_all_done"]
    short, load = batch(checkpoint_records=None, visibility_timeout_s=120.0, max_attempts=2)
    c = completes(tweak(short, replicas=2, concurrency=2), ("backlog", 2, 1800.0), deadline_s=6 * 3600)
    print(f"- visibility timeout 120 s < Item の処理時間: checker={c['checked']}, simulator abandoned={c['abandoned']}, "
          f"timely の仮定が破れた回数={c['timely_assumption_broken']} -> {c['verdict']}")
    assert c["checked"] == "Holds" and c["abandoned"] > 0 and c["timely_assumption_broken"] > 0 and c["verdict"] == "NotMet"

    print("== D. [系統 4, 5] batch。障害の時刻は入力。checkpoint と並列の単位は別")
    stage, load = batch()
    r = simulate(stage, load)
    print(f"- 障害なし、1000 records ごとに checkpoint: 完了 {hms(r['completion_s'])}")
    assert hms(r["completion_s"]) == "3時間35分"
    c = completes(stage, load, deadline_s=6 * 3600)
    print(f"- Worker 1 台停止を 8 つの時刻で試す: 最悪 {hms(c['worst_s'])}, duplicates={c['duplicates']} -> {c['verdict']}")
    assert c["verdict"] == "Met" and c["duplicates"] == 0
    stage_n, load_n = batch(checkpoint_records=None)
    r = simulate(stage_n, load_n)
    print(f"- 障害なし、checkpoint なし ({load_n[1]} Items): 完了 {hms(r['completion_s'])}")
    assert hms(r["completion_s"]) == "3時間35分"
    c = completes(stage_n, load_n, deadline_s=6 * 3600)
    print(f"- checkpoint なしで Worker 1 台停止: 最悪 {hms(c['worst_s'])} -> {c['verdict']}")
    assert c["verdict"] == "NotMet"
    stage_d, load_d = batch(idempotent=False)
    c = completes(stage_d, load_d, deadline_s=6 * 3600)
    print(f"- 冪等なしで Worker 1 台停止: duplicates={c['duplicates']} (checker: "
          f"{failed(check(tweak(stage_d, replicas=2, max_attempts=2)))})")
    assert c["duplicates"] > 0
    early, load_e = batch(checkpoint_records=None)
    r = simulate(tweak(early, ack="before_effect"), load_e, faults=[(5000.0, "crash", 0)])
    print(f"- effect の前に ack、checkpoint なしで Worker 1 台停止: lost={r['lost']}, safety_ok={r['safety_ok']}")
    assert r["lost"] == 1 and not r["safety_ok"]
    a = simulate(stage, load, faults=[(5000.0, "crash", 0)], seed=7)
    b = simulate(stage, load, faults=[(5000.0, "crash", 0)], seed=7)
    assert {k: v for k, v in a.items() if k != "bad_by_s"} == {k: v for k, v in b.items() if k != "bad_by_s"}
    print("- 同じ入力と seed を 2 回: 出力は一致")

    print("== E. [系統 6] Latency は全 request を母集団にする")
    r = simulate(tweak(WEB, timeout_s=0.1), ("open", 500, 20), faults=[(0.0, "crash", 0)])
    print(f"- 過負荷で timeout 0.1 s: 成功率 {r['success']:.2%}, 成功分の p99={r['p99_ms']:.0f} ms, "
          f"300 ms 以内は全体の {r['within_threshold']:.2%} -> Latency(99%) NotMet")
    assert r["within_threshold"] < 0.99
    r = simulate(WEB, ("open", 200, 60), faults=[(0.0, "crash", 0)])
    print(f"- App 1 台停止、200 req/s: 成功率 {r['success']:.2%}, 300 ms 以内 {r['within_threshold']:.2%}, "
          f"p99={r['p99_ms']:.0f} ms, computed capacity={(WEB.pool.replicas - 1) * WEB.pool.concurrency / WEB.pool.service_s:.0f}")
    assert r["success"] == 1.0 and r["within_threshold"] >= 0.99

    print("== F. error budget arithmetic from the memo")
    allowed = 30 * 24 * 60 * (1 - 0.9995)
    print(f"- 許容停止 {allowed:.2f} 分, 10 分停止後 {1 - 10 / (30 * 24 * 60):.4%}, "
          f"消費 {10 / allowed:.1%}, 残り {allowed - 10:.2f} 分")
    assert round(allowed, 2) == 21.60

    if quick:
        print("quick: [系統 3] の長い実行は省いた")
        return
    print("== G. [系統 3] Availability。回復するまで測り、割り算の結果をそのまま答えにしない")
    rows = [
        ("WEB (retry 2 回)、DB failover 30 s", WEB, 200, ("store_fail",)),
        ("retry なし、DB failover 30 s", tweak(WEB, max_attempts=1), 200, ("store_fail",)),
        ("retry 3 回、DB failover 30 s", tweak(WEB, max_attempts=3), 200, ("store_fail",)),
        ("WEB、App 1 台停止", WEB, 200, ("crash", 0)),
        ("WEB、ピーク 500 req/s、App 1 台停止", WEB, 500, ("crash", 0)),
    ]
    got = {}
    for label, stage, rate, fault in rows:
        verdict, answer, c = availability(stage, rate, fault)
        detail = (f"損失 {c['lost']} requests, 回復まで {c['recovery_s']:.0f} s" if c["recovered"]
                  else f"{c['horizon']} s 観測しても回復せず, それまでの損失 {c['lost_so_far']}")
        print(f"- {label}: {verdict}, {answer} ({detail}, 障害なしの失敗率 {c['baseline_bad']:.2%})")
        got[label] = (verdict, answer)
    assert got["retry 3 回、DB failover 30 s"] == ("NotMet", "回復しない")
    assert got["WEB、App 1 台停止"] == ("Met", "回数の上限なし")
    assert got["WEB、ピーク 500 req/s、App 1 台停止"] == ("NotMet", "障害なしで予算を超える")
    assert got["WEB (retry 2 回)、DB failover 30 s"][0] == "Met"
    print("OK: all assertions passed")


if __name__ == "__main__":
    main(quick=len(sys.argv) > 1 and sys.argv[1] == "quick")
