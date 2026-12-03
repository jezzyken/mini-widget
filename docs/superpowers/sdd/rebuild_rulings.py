import io, os, re

HERE = os.path.dirname(os.path.abspath(__file__))
LEDGER = os.path.join(HERE, "progress.md")
OUT = os.path.join(HERE, "final-rulings.md")

lines = io.open(LEDGER, encoding="utf-8").read().splitlines()

patterns = [
    re.compile(r"^\s*[-#>*\s]*\**Ruling R(\d+)\s*[—–:-]\s*(.+?)\**\s*$"),
    re.compile(r"^\s*[-#>*\s]*\**R(\d+)\**\s*[—–:-]\s*(.+?)\**\s*$"),
]

seen, order = {}, []
for idx, ln in enumerate(lines):
    for pat in patterns:
        m = pat.match(ln)
        if not m:
            continue
        n = int(m.group(1))
        body = m.group(2).strip()
        if n in seen:
            break
        if len(body) < 30 or body.startswith("applies to"):
            break
        extra = []
        j = idx + 1
        while j < len(lines) and lines[j].strip() and not lines[j].lstrip().startswith(("#", "-", "*")):
            extra.append(lines[j].strip())
            j += 1
        if extra:
            body = body + " " + " ".join(extra)
        body = " ".join(body.split())
        if len(body) > 430:
            body = body[:430].rsplit(" ", 1)[0] + " ..."
        seen[n] = body
        order.append(n)
        break

supplement = {
    24: "`projects_root()` falls back to `std::env::temp_dir()` when `USERPROFILE` is unset, mirroring `key::claude_settings_path()`.",
    25: "Keep the current `fire` behaviour for an empty text block — the spec's condition is met and a blank excerpt only affects the toast's preview line.",
    26: "The poll loop must CLEAR `last_ok` (set it to `None`) when a poll fails, so `compute_indicator` yields `Stale` immediately on failure. [REVERSED by R51 — a failed poll must no longer destroy the timestamp the countdowns are aged from.]",
    43: "The alarm fires AFTER the watch lock is released, and re-checks under the alarm lock that the watch is still armed and still points at the same session.",
    44: "`refresh_now`'s error path must EMIT the view before returning `Err` (R44a), and the watch loop must re-check under the alarm lock that the watch is still armed before firing (R44b).",
}
for n, body in supplement.items():
    if n not in seen:
        seen[n] = body
        order.append(n)
order.sort()

out = []
out.append("# Every ruling I made — MiniMax usage widget")
out.append("")
out.append(f"{len(order)} rulings (R{order[0]}–R{order[-1]}; R48 was never used).")
out.append("")
out.append("This is the exhaustive list the final handoff must contain — one line")
out.append("each, in the order they were made. The full reasoning sits in")
out.append("`progress.md` beside each ruling.")
out.append("")
for n in order:
    out.append(f"- **R{n}** — {seen[n]}")
out.append("")

io.open(OUT, "w", encoding="utf-8").write("\n".join(out))
print(f"wrote {OUT} with {len(order)} rulings; missing: {[n for n in range(1, order[-1] + 1) if n not in seen]}")
