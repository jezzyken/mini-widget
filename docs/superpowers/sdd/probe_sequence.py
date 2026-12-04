"""Dump the ordered event sequence of ONE session so the real ordering is visible."""
import io, json, os, sys

sess = sys.argv[1]
root = os.path.join(os.environ["USERPROFILE"], ".claude", "projects")
path = None
for p in glob_paths(root, sess) if False else []:
    pass

import glob
cands = glob.glob(os.path.join(root, "*", sess + ".jsonl"))
if not cands:
    print("no transcript for", sess)
    sys.exit(1)
path = cands[0]
print("transcript:", path)
print()

def brief(content):
    if isinstance(content, str):
        s = content
    elif isinstance(content, list):
        parts = []
        for b in content:
            if isinstance(b, dict):
                if b.get("type") == "text":
                    parts.append("TEXT:" + (b.get("text") or "")[:90].replace("\n", " "))
                elif b.get("type") == "tool_use":
                    parts.append("TOOL_USE[%s] %s" % (b.get("name"), b.get("id")))
                elif b.get("type") == "thinking":
                    parts.append("THINKING")
                else:
                    parts.append(b.get("type"))
            else:
                parts.append(str(b)[:40])
        s = " | ".join(parts)
    else:
        s = str(content)
    return " ".join(s.split())[:150]

n = 0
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
            sr = msg.get("stop_reason")
            c = msg.get("content")
            if sr == "end_turn":
                print("%4d END_TURN      %s" % (n, brief(c)))
            elif sr:
                print("%4d assistant(%s) %s" % (n, sr, brief(c)))
        elif t == "system":
            print("%4d SYSTEM %-14s pending=%s" % (n, o.get("subtype"), o.get("pendingBackgroundAgentCount")))
        elif t == "queue-operation":
            c = o.get("content")
            tag = ""
            if isinstance(c, str) and "<task-notification>" in c:
                a = c.find("<summary>")
                b = c.find("</summary>", a)
                tag = " -> " + (c[a + 9:b] if b > 0 else "?")
            print("%4d QUEUE %-12s%s" % (n, o.get("operation"), tag))
        elif t == "user":
            c = o.get("message", {}).get("content")
            s = brief(c)
            if "<task-notification>" in str(c):
                print("%4d USER-NOTIF    %s" % (n, s))
        n += 1
