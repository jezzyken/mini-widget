"""Follow-up: can we tell that background work has FINISHED, and how?

Checks three candidate signals:
  1. system/turn_duration's pendingBackgroundAgentCount
  2. the Agent tool_use id -> <task-notification><tool-use-id> mapping
  3. notifications delivered as a plain `user` entry instead of a queue-operation
"""
import io, json, os, glob, collections

ROOT = os.path.join(os.environ["USERPROFILE"], ".claude", "projects")
files = sorted(glob.glob(os.path.join(ROOT, "*", "*.jsonl")))

def tags(content):
    out = {}
    for name in ("task-id", "tool-use-id", "status", "summary"):
        a = content.find("<%s>" % name)
        if a < 0:
            out[name] = None
            continue
        b = content.find("</%s>" % name, a)
        out[name] = content[a + len(name) + 2:b] if b > 0 else None
    return out

seq_stats = collections.Counter()
agent_ids_seen = collections.Counter()
bash_bg_ids = set()
notif_by_q = {}
notif_by_user = {}
pending_series = collections.Counter()
gap_examples = []

for path in files:
    sess = os.path.basename(path)[:-6]
    timeline = []          # (kind, payload)
    agents = set()
    with io.open(path, encoding="utf-8", errors="replace") as fh:
        for line in fh:
            line = line.strip()
            if not line:
                continue
            try:
                o = json.loads(line)
            except ValueError:
                continue
            t = o.get("type")
            if t == "assistant":
                msg = o.get("message") or {}
                content = msg.get("content")
                if isinstance(content, list):
                    for b in content:
                        if isinstance(b, dict) and b.get("type") == "tool_use":
                            if b.get("name") in ("Agent", "Task"):
                                agents.add(b.get("id"))
                                timeline.append(("agent_launch", b.get("id")))
                            elif b.get("name") == "Bash":
                                inp = b.get("input") or {}
                                if isinstance(inp, dict) and inp.get("run_in_background"):
                                    bash_bg_ids.add(b.get("id"))
                                    timeline.append(("bg_launch", b.get("id")))
                if msg.get("stop_reason") == "end_turn":
                    timeline.append(("end_turn", None))
            elif t == "system" and o.get("subtype") == "turn_duration":
                timeline.append(("turn_duration", o.get("pendingBackgroundAgentCount")))
            elif t == "queue-operation" and o.get("operation") == "enqueue":
                c = o.get("content")
                if isinstance(c, str) and "<task-notification>" in c:
                    g = tags(c)
                    notif_by_q.setdefault(sess, []).append(g)
                    timeline.append(("notif_q", g.get("tool-use-id")))
            elif t == "user":
                c = o.get("message", {}).get("content")
                if isinstance(c, str) and "<task-notification>" in c:
                    g = tags(c)
                    notif_by_user.setdefault(sess, []).append(g)
                    timeline.append(("notif_user", g.get("tool-use-id")))

    q_ids = {g.get("tool-use-id") for g in notif_by_q.get(sess, []) if g.get("tool-use-id")}
    u_ids = {g.get("tool-use-id") for g in notif_by_user.get(sess, []) if g.get("tool-use-id")}
    for i in agents:
        agent_ids_seen["total"] += 1
        if i in q_ids:
            agent_ids_seen["matched_queue"] += 1
        elif i in u_ids:
            agent_ids_seen["matched_user_only"] += 1
        else:
            agent_ids_seen["unmatched"] += 1

    # does a turn_duration reporting 0 follow the last agent completion?
    outstanding = set()
    last_agent_done_at = None
    zero_after = 0
    nonzero_after = 0
    none_after = 0
    for kind, payload in timeline:
        if kind == "agent_launch":
            outstanding.add(payload)
        elif kind in ("notif_q", "notif_user"):
            outstanding.discard(payload)
            if not outstanding:
                last_agent_done_at = True
        elif kind == "turn_duration" and last_agent_done_at:
            if payload == 0:
                zero_after += 1
            elif payload is None:
                none_after += 1
            else:
                nonzero_after += 1
            last_agent_done_at = None
    if zero_after or nonzero_after or none_after:
        seq_stats["sessions_with_agent"] += 1
        seq_stats["zero_after_last_agent"] += zero_after
        seq_stats["nonzero_after_last_agent"] += nonzero_after
        seq_stats["none_after_last_agent"] += none_after

    # what does pendingBackgroundAgentCount look like across the session?
    for kind, payload in timeline:
        if kind == "turn_duration":
            pending_series[payload] += 1

print("Agent tool_use ids:")
for k, v in sorted(agent_ids_seen.items()):
    print(f"  {k}: {v}")
print()
print("after the last agent completed, the next turn_duration reported:")
for k, v in sorted(seq_stats.items()):
    print(f"  {k}: {v}")
print()
print("all turn_duration pendingBackgroundAgentCount values:", dict(sorted(
    pending_series.items(), key=lambda kv: (kv[0] is None, kv[0]))))
print()
print("sessions where a background Bash was launched:", len(bash_bg_ids))
