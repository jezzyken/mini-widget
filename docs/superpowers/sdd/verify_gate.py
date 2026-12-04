"""End-to-end check of the alarm idle gate against the running widget.

The widget watches a Claude Code transcript and rings only when the session
goes idle. This drives a synthetic transcript through the three states and
captures the card at each one, so the three captures can be compared:

  1. a turn finishes            -> the gate holds the answer, no alarm
  2. a turn end says a subagent is still running -> still no alarm
  3. a turn end says nothing is pending -> the gate releases, the alarm rings

Usage: python verify_gate.py <session-id> <capture-prefix>
"""
import json
import subprocess
import sys
import time
from pathlib import Path

PROJECTS = Path.home() / ".claude" / "projects" / "C--Users-jezre-Documents-proj-mini-widget"
HERE = Path(__file__).resolve().parent
CAPTURE = HERE / "capture_pw.py"


def completion_line(text):
    return json.dumps({
        "type": "assistant",
        "isSidechain": False,
        "uuid": "11111111-2222-3333-4444-555555555555",
        "timestamp": "2026-12-04T12:00:00.000Z",
        "message": {
            "id": "msg_01",
            "type": "message",
            "role": "assistant",
            "model": "claude-sonnet-5",
            "stop_reason": "end_turn",
            "content": [{"type": "text", "text": text}],
        },
    })


def turn_end_line(pending):
    record = {
        "type": "system",
        "subtype": "turn_duration",
        "durationMs": 12345,
        "messageCount": 7,
    }
    if pending is not None:
        record["pendingBackgroundAgentCount"] = pending
    return json.dumps(record)


def append(transcript, line):
    with transcript.open("a", encoding="utf-8") as handle:
        handle.write(line + "\n")
        handle.flush()


def shoot(prefix, tag):
    out = HERE / f"{prefix}-{tag}.png"
    subprocess.run([sys.executable, str(CAPTURE), str(out)], check=False)
    return out


def main():
    session_id = sys.argv[1]
    prefix = sys.argv[2]
    transcript = PROJECTS / f"{session_id}.jsonl"

    PROJECTS.mkdir(parents=True, exist_ok=True)
    # The transcript must already exist and be empty BEFORE the widget starts:
    # the tailer arms at the end of the file, so everything written from here
    # on is new. Truncating it now would look like the file shrank.
    if not transcript.exists():
        print("ERROR: the transcript must exist and be empty before the widget starts")
        return 1
    print("transcript:", transcript, "size", transcript.stat().st_size)

    time.sleep(2)
    a = shoot(prefix, "1-turn-finished")
    print("step 1: a turn finished, nothing is pending yet")

    append(transcript, completion_line("The build is green."))
    time.sleep(7)
    b = shoot(prefix, "2-completion-held")
    print("step 2: the completion is in the transcript")

    append(transcript, turn_end_line(1))
    time.sleep(7)
    c = shoot(prefix, "3-subagent-pending")
    print("step 3: a turn end says one subagent is still running")

    append(transcript, turn_end_line(None))
    time.sleep(7)
    d = shoot(prefix, "4-idle-released")
    print("step 4: a turn end says nothing is pending")

    print("captures:", a.name, b.name, c.name, d.name)


if __name__ == "__main__":
    main()
