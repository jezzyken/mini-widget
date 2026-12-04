"""Is the turn_duration entry a reliable partner for an end_turn?

For every system/turn_duration entry, look at the preceding and the following
transcript entry. We need to know:
  - is the entry immediately before it always an assistant end_turn?
  - does a turn_duration ever appear in the middle of a turn (i.e. followed by
    more assistant work)?
"""
import io, json, os, glob, collections

ROOT = os.path.join(os.environ["USERPROFILE"], ".claude", "projects")
files = sorted(glob.glob(os.path.join(ROOT, "*", "*.jsonl")))

before = collections.Counter()
after = collections.Counter()
pairs = collections.Counter()
text_then_td = 0
text_then_td_then_more = 0
examples = []

def kind(o):
    t = o.get("type")
    if t == "assistant":
        msg = o.get("message") or {}
        sr = msg.get("stop_reason")
        c = msg.get("content")
        has_text = False
        if isinstance(c, list):
            for b in c:
                if isinstance(b, dict) and b.get("type") == "text":
                    has_text = True
        if sr == "end_turn":
            return "END_TURN_TEXT" if has_text else ("END_TURN_THINKING" if not has_text else "END_TURN")
        if sr == "tool_use":
            return "ASSISTANT_TOOL_USE"
        return "ASSISTANT_" + str(sr)
    if t == "system":
        return "SYSTEM_" + str(o.get("subtype"))
    if t == "user":
        return "USER"
    if t == "queue-operation":
        return "QUEUE_" + str(o.get("operation"))
    return t

for path in files:
    prev_kind = None
    pending_td = False
    td_text = None
    with io.open(path, encoding="utf-8", errors="replace") as fh:
        for line in fh:
            line = line.strip()
            if not line:
                continue
            try:
                o = json.loads(line)
            except ValueError:
                continue
            k = kind(o)
            if pending_td:
                after[k] += 1
                pending_td = False
                if k.startswith("ASSISTANT") or k == "END_TURN_TEXT":
                    text_then_td_then_more += 1
                    if len(examples) < 6:
                        examples.append(("turn_duration followed by", td_text, "->", k))
            if o.get("type") == "system" and o.get("subtype") == "turn_duration":
                before[prev_kind] += 1
                pending_td = True
                td_text = str(o.get("pendingBackgroundAgentCount"))
                pairs[(prev_kind, str(o.get("pendingBackgroundAgentCount")))] += 1
            prev_kind = k

print("=== what comes IMMEDIATELY BEFORE a turn_duration ===")
for k, v in before.most_common():
    print("  %-22s %d" % (k, v))
print()
print("=== what comes IMMEDIATELY AFTER a turn_duration ===")
for k, v in after.most_common():
    print("  %-22s %d" % (k, v))
print()
print("=== (before, pending) pairs ===")
for k, v in pairs.most_common(14):
    print("  %-30s %d" % (str(k), v))
print()
print("turn_duration immediately followed by more assistant work:", text_then_td_then_more)
for e in examples:
    print("   ", e)
