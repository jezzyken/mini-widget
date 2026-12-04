"""Do background COMMAND notifications carry the tool_use id of the Bash call?

We need this to track outstanding background shell commands ourselves, because
pendingBackgroundAgentCount demonstrably ignores them.
"""
import io, json, os, glob

ROOT = os.path.join(os.environ["USERPROFILE"], ".claude", "projects")
files = sorted(glob.glob(os.path.join(ROOT, "*", "*.jsonl")))

launched = 0
notified = 0
matched = 0
cmd_launched = 0
cmd_notified = 0
cmd_matched = 0
other_matched = 0

for path in files:
    live = {}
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
                            name = b.get("name")
                            inp = b.get("input") or {}
                            if name in ("Agent", "Task"):
                                launched += 1
                                live[b.get("id")] = "agent"
                            elif name == "Bash" and isinstance(inp, dict) and inp.get("run_in_background"):
                                cmd_launched += 1
                                live[b.get("id")] = "cmd"
            elif t == "queue-operation" and o.get("operation") == "enqueue":
                c = o.get("content")
                if not isinstance(c, str) or "<task-notification>" not in c:
                    continue
                a = c.find("<tool-use-id>")
                b = c.find("</tool-use-id>", a)
                tid = c[a + 13:b] if a >= 0 and b > 0 else None
                s = c.find("<summary>")
                e = c.find("</summary>", s)
                summ = c[s + 9:e] if s >= 0 and e > 0 else ""
                notified += 1
                if tid in live:
                    matched += 1
                    if live[tid] == "cmd":
                        cmd_matched += 1
                    else:
                        other_matched += 1
                    live.pop(tid)
                elif summ.startswith("Background command"):
                    cmd_notified += 1

print("agent launches           :", launched)
print("background bash launches :", cmd_launched)
print("notifications enqueued   :", notified)
print("  whose tool-use-id matched a launch :", matched)
print("    of those, a background bash       :", cmd_matched)
print("    of those, an agent                :", other_matched)
print("  Background-command notifications with NO matching id :", cmd_notified)
