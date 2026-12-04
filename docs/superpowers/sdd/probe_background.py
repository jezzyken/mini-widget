"""What does a Claude Code transcript actually record about background work?

Question: can we tell, from the parent's transcript alone, whether a background
agent or command is still running at the moment a turn ends?
"""
import io, json, os, glob, collections

ROOT = os.path.join(os.environ["USERPROFILE"], ".claude", "projects")

files = sorted(glob.glob(os.path.join(ROOT, "*", "*.jsonl")))
print(f"main transcripts: {len(files)}")

tool_use_ids = {}          # session -> set of Agent tool_use ids
notif_ids = collections.Counter()
statuses = collections.Counter()
kinds = collections.Counter()
turn_duration_pending = collections.Counter()
end_turn_with_outstanding = 0
end_turn_total = 0
sessions_with_agent = 0

for path in files:
    sess = os.path.basename(path)[:-6]
    agents = set()
    outstanding = set()
    pending_turn = None
    saw_end_turn = False
    try:
        fh = io.open(path, encoding="utf-8", errors="replace")
    except OSError:
        continue
    with fh:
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
                            nm = b.get("name")
                            if nm in ("Agent", "Task"):
                                agents.add(b.get("id"))
                                outstanding.add(b.get("id"))
                if msg.get("stop_reason") == "end_turn":
                    end_turn_total += 1
                    saw_end_turn = True
                    if outstanding:
                        end_turn_with_outstanding += 1
            elif t == "queue-operation":
                if o.get("operation") != "enqueue":
                    continue
                content = o.get("content")
                if not isinstance(content, str) or "<task-notification>" not in content:
                    continue
                def tag(name):
                    a = content.find("<%s>" % name)
                    if a < 0:
                        return None
                    b = content.find("</%s>" % name, a)
                    return content[a + len(name) + 2:b] if b > 0 else None
                tid = tag("tool-use-id")
                st = tag("status")
                summ = tag("summary") or ""
                statuses[st] += 1
                if summ.startswith("Background agent"):
                    kinds["agent"] += 1
                elif summ.startswith("Background command"):
                    kinds["command"] += 1
                else:
                    kinds["other:" + summ[:40]] += 1
                if tid:
                    notif_ids[tid] += 1
                    outstanding.discard(tid)
            elif t == "system":
                if o.get("subtype") == "turn_duration":
                    v = o.get("pendingBackgroundAgentCount")
                    turn_duration_pending[v] += 1
                    pending_turn = v
    tool_use_ids[sess] = agents
    if agents:
        sessions_with_agent += 1

print(f"sessions that used the Agent tool: {sessions_with_agent}")
print(f"end_turn entries total: {end_turn_total}")
print(f"end_turn entries while an agent was outstanding: {end_turn_with_outstanding}")
print()
print("notification statuses:", dict(statuses))
print("notification kinds:", dict(kinds))
print("turn_duration pendingBackgroundAgentCount values:", dict(turn_duration_pending))
print()
dupes = {k: v for k, v in notif_ids.items() if v > 1}
print(f"notifications whose tool-use-id matched an Agent call: {len(notif_ids)}")
print(f"  of those, seen more than once: {len(dupes)}")
print()
# does every Agent tool_use id get a matching notification?
matched = 0
unmatched = 0
for sess, ids in tool_use_ids.items():
    for i in ids:
        if i in notif_ids:
            matched += 1
        else:
            unmatched += 1
print(f"Agent tool_use ids with a matching completion notification: {matched}")
print(f"Agent tool_use ids with NO matching notification:        {unmatched}")
