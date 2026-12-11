#!/usr/bin/env python3
"""Make many steps in a real project, then try `tracewise forget` on them.

    python3 scripts/try-forget-steps.py ~/Developer/test/tw [steps]

Writes `steps` saves (default 1000) round-robin over 4 files under `forget-test/`, as three actors in turns of 100 steps
(claude, codex, you). Every 4th step gets a reason with `tracewise note`. Then it checks, with the clock moved ahead so
everything counts as old: merge every 100 steps, merge per 1h window, which steps can still be restored, that `why`
keeps the reasons, a whole-session undo, deleting one actor's records, `doctor --gc` and `--verify`, and how long the
reading commands take before and after.

The project's history is changed for good (that is the point); the files it writes live in `forget-test/`.
"""
import json
import os
import subprocess
import sys
import time

project = os.path.abspath(os.path.expanduser(sys.argv[1] if len(sys.argv) > 1 else "."))
steps = int(sys.argv[2]) if len(sys.argv) > 2 else 1000
tw = os.environ.get("TRACEWISE", os.path.expanduser("~/.tracewise/bin/tracewise"))
FILES = [f"forget-test/file{n}.py" for n in range(1, 5)]
ACTORS = ["agent:claude:try-s1", "agent:codex:try-c1", "human:me"]
LATER = "2099-01-01T00:00:00Z"

env0 = {k: v for k, v in os.environ.items() if k not in ("CLAUDECODE", "CLAUDE_CODE_SESSION_ID", "TRACEWISE_ACTOR")}


def run(args, actor="human:me", extra=None, check=True):
    env = dict(env0, TRACEWISE_ACTOR=actor, **(extra or {}))
    p = subprocess.run([tw, *args], cwd=project, env=env, capture_output=True, text=True)
    if check and p.returncode != 0:
        sys.exit(f"FAILED: tracewise {' '.join(args)}\n{p.stdout}{p.stderr}")
    return p


def timed(args, **kw):
    t = time.time()
    p = run(args, **kw)
    return p, (time.time() - t) * 1000


def later(args, **kw):
    """As the person, with the clock in 2099 and no grace for fresh versions: every record is old enough to forget."""
    return run(args, extra={"TRACEWISE_NOW": LATER, "TRACEWISE_GC_GRACE_SECS": "0"}, **kw)


def log():
    return json.loads(run(["log", "--json"]).stdout)


def speed(label):
    out = []
    for args in (["log", "--limit", "50"], ["blame", FILES[0]], ["why", f"{FILES[0]}:7"], ["status"]):
        _, ms = timed(args)
        out.append(f"{args[0]} {ms:.0f}ms")
    print(f"  speed {label}: " + ", ".join(out))


ok = True


def check(cond, what):
    global ok
    print(("  ok    " if cond else "  FAIL  ") + what)
    ok &= bool(cond)


print(f"project {project}, {steps} steps, tracewise {tw}")
os.makedirs(os.path.join(project, "forget-test"), exist_ok=True)
lines = {f: [f"{f} line {i}" for i in range(200)] for f in FILES}
start = len(log())
noted = {}  # step -> (change id, file, line, reason)
t0 = time.time()
for i in range(1, steps + 1):
    f = FILES[(i - 1) % 4]
    actor = ACTORS[((i - 1) // 100) % 3]
    line = (i * 7) % 200
    lines[f][line] = f"{f} line {line}: changed at step {i}"
    with open(os.path.join(project, f), "w") as fh:
        fh.write("\n".join(lines[f]) + "\n")
    changes = json.loads(run(["scan", "--json"], actor=actor).stdout)["changes"]
    ids = [c if isinstance(c, str) else c["id"] for c in changes]
    if i % 4 == 0 and ids:
        reason = f"step {i}: reason for line {line}"
        run(["note", ids[-1], reason], actor=actor)
        noted[i] = (ids[-1], f, line, reason)
    if i % 100 == 0:
        print(f"  {i} steps, {time.time() - t0:.0f}s")
rows = log()
print(f"made {len(rows) - start} records ({len(noted)} with a reason) in {time.time() - t0:.0f}s")

print("\n== before")
check(run(["doctor", "--verify"]).returncode == 0, "doctor --verify")
speed("before")

print("\n== merge every 100 steps")
dry = json.loads(later(["forget", "--merge", "100", "--dry-run", "--json"]).stdout)
print(f"  would: {dry['runs']} runs, {dry['records']} records, {dry['versions']} versions")
done = json.loads(later(["forget", "--merge", "100", "--yes", "--json"]).stdout)
print(f"  done: {done['versions']} versions let go, history {done['bytes_before'] // 1024} KB -> {done['bytes_after'] // 1024} KB")
check(len(log()) == len(rows), "every record kept")
check(run(["doctor", "--verify"], check=False).returncode == 0, "doctor --verify after the merge")

print("\n== reasons survive")
sample = list(noted.items())[:: max(1, len(noted) // 10)]
kept = 0
for step, (cid, f, line, reason) in sample:
    shown = run(["show", cid, "--json"]).stdout
    kept += reason in shown
check(kept == len(sample), f"`show` still has the reason of {kept}/{len(sample)} noted steps")
last_noted = max(noted)
cid, f, line, reason = noted[last_noted]
why = run(["why", f"{f}:{line + 1}"]).stdout
check(reason in why, f"`why {f}:{line + 1}` gives its reason")

print("\n== which steps of file1 can still be restored")
mine = [c for c in log() if c["path"] == FILES[0]][::-1]  # oldest first
restorable = []
# every 5th step only: each restore is itself a new record
for n, c in list(enumerate(mine, 1))[4::5]:
    if run(["restore", FILES[0], "--at", c["id"]], check=False).returncode == 0:
        restorable.append(n)
print(f"  {len(restorable)} of {len(mine[4::5])} probed steps of {FILES[0]}: {restorable[:12]}{' ...' if len(restorable) > 12 else ''}")
check(0 < len(restorable) < len(mine), "some steps restorable, the merged ones not")
with open(os.path.join(project, FILES[0]), "w") as fh:  # back to the newest text before going on
    fh.write("\n".join(lines[FILES[0]]) + "\n")
run(["scan"])

print("\n== merge per 1h window (everything is from one hour, so most of what is left goes)")
w = json.loads(later(["forget", "--merge", "1h", "--yes", "--json"]).stdout)
print(f"  {w['runs']} runs, {w['versions']} more versions let go")
check(run(["doctor", "--verify"], check=False).returncode == 0, "doctor --verify after the window merge")

print("\n== undo claude's whole session (dry run)")
u = run(["undo", "--session", "try-s1", "--dry-run"], check=False)
check(u.returncode == 0, f"undo --session try-s1 --dry-run: {(u.stdout + u.stderr).strip()[:120]}")

if steps <= 100:
    print("\n(fewer than 101 steps: codex made none, so deleting is not tried)")
print("\n== delete codex's records")
before = len(log())
d = json.loads(later(["forget", "--actor", "codex", "--path", "forget-test/**", "--yes", "--json"]).stdout)
check((d["removed"] > 0 or steps <= 100) and len(log()) == before - d["removed"], f"deleted {d['removed']} records")
check(run(["doctor", "--verify"], check=False).returncode == 0, "doctor --verify after deleting")

print("\n== gc and speed after")
gc = run(["doctor", "--gc"], extra={"TRACEWISE_GC_GRACE_SECS": "0"}).stdout.strip().replace("\n", "; ")
print(f"  {gc}")
check(run(["doctor", "--verify"], check=False).returncode == 0, "doctor --verify after gc")
speed("after")

print("\nALL OK" if ok else "\nSOME CHECKS FAILED")
sys.exit(0 if ok else 1)
