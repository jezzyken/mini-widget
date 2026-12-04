"""Does pendingBackgroundAgentCount count background COMMANDS too, or only agents?

For every turn_duration entry, compare the reported count with what we can
independently work out:
  outstanding_agent_launches  -  agent_notifications
  outstanding_bg_bash_launches - bg_command_notifications
"""
import io, json, os, glob, collections

ROOT = os.path.join(os.environ["USERPROFILE"], ".claude", "projects")
files = sorted(glob.glob(os.path.join(ROOT, "*", "*.jsonl")))

def tool_id(content):
    a = content.find("<tool-use-id>")
    if a < 0:
        return None
    b = content.find("</tool-use-id>", a)
    return content[a + 13:b] if b > 0 else None

def summary(content):
    a = content.find("<summary>")
    if a < 0:
        return ""
    b = content.find("</summary>", a)
    return content[a + 9:b] if b > 0 else ""

agree_agents = agree_commands = 0
total = 0
mismatch_examples = []
delta = collections.Counter()

for path in files:
    live_agents = set()
    live_cmds = set()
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
                c = msg.get("content")
                if isinstance(c, list):
                    for b in c:
                        if isinstance(b, dict) and b.get("type") == "tool_use":
                            if b.get("name") in ("Agent", "Task"):
                                live_agents.add(b.get("id"))
                            elif b.get("name") == "Bash":
                                inp = b.get("input") or {}
                                if isinstance(inp, dict) and inp.get("run_in_background"):
                                    live_cmds.add(b.get("id"))
            elif t == "queue-operation" and o.get("operation") == "enqueue":
                c = o.get("content")
                if isinstance(c, str) and "<task-notification>" in c:
                    tid = tool_id(c)
                    s = summary(c)
                    if s.startswith("Agent"):
                        live_agents.discard(tid)
                    elif s.startswith("Background command"):
                        live_cmds.discard(tid)
            elif t == "system" and o.get("subtype") == "turn_duration":
                reported = o.get("pendingBackgroundAgentCount")
                reported = 0 if reported is None else reported
                na, nc = len(live_agents), len(live_cmds)
                total += 1
                delta[(reported, na, nc)] += 1
                if reported == na:
                    agree_agents += 1
                if reported == nc:
                    agree_commands += 1
                if reported != na and reported != nc and len(mismatch_examples) < 8:
                    mismatch_examples.append((reported, na, nc))

print(f"turn_duration entries compared: {total}")
print(f"  reported == outstanding AGENT launches:        {agree_agents} ({100*agree_agents//max(total,1)}%)")
print(f"  reported == outstanding BACKGROUND COMMANDS:    {agree_commands} ({100*agree_commands//max(total,1)}%)")
print()
print("mismatches (reported, agents, commands):")
for m in mismatch_examples:
    print("  ", m)
print()
print("most common (reported, agents, commands):")
for k, v in delta.most_common(12):
    print("  ", k, v)
