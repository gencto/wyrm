#!/usr/bin/env python3
"""standctl: the test stand on a board, kept by one manifest (tool/stand/README.md).

Runs on the board as root, Python standard library only:

    standctl status [--json]      every component: unit state, memory against its budget, check
    standctl up <profile>         start and enable a profile, if its budget fits the memory
    standctl down <profile>       stop and disable a profile
    standctl budget               budgets per profile against the memory of the host

`status` ends with 1 when a component of a running profile is down or fails its check.
"""

import argparse
import json
import os
import socket
import ssl
import subprocess
import sys
import urllib.request

HERE = os.path.dirname(os.path.realpath(__file__))
TIMEOUT_S = 4


def load(path):
    with open(path, encoding="utf-8") as f:
        m = json.load(f)
    if m.get("format") != "wyrm-stand/1":
        sys.exit(f"{path}: format is not wyrm-stand/1")
    ids = [c["id"] for c in m["components"]]
    if len(ids) != len(set(ids)):
        sys.exit(f"{path}: a component id stands twice")
    for c in m["components"]:
        if c["profile"] not in m["profiles"]:
            sys.exit(f"{path}: {c['id']}: no profile {c['profile']}")
    return m


def show(unit, *props):
    out = subprocess.run(
        ["systemctl", "show", unit, "--property=" + ",".join(props)],
        capture_output=True, text=True, check=False,
    ).stdout
    return dict(line.split("=", 1) for line in out.splitlines() if "=" in line)


def unit_state(unit):
    p = show(unit, "ActiveState", "UnitFileState", "MemoryCurrent", "NRestarts")
    mem = p.get("MemoryCurrent", "")
    return {
        "active": p.get("ActiveState", "unknown"),
        "enabled": p.get("UnitFileState", "") in ("enabled", "enabled-runtime"),
        "mem_mb": int(mem) // (1 << 20) if mem.isdigit() else None,
        "restarts": int(p["NRestarts"]) if p.get("NRestarts", "").isdigit() else 0,
    }


def check(spec):
    """None when there is no check or it passes, else why it fails."""
    if not spec:
        return None
    try:
        if "tcp" in spec:
            host, port = spec["tcp"].rsplit(":", 1)
            socket.create_connection((host, int(port)), TIMEOUT_S).close()
            return None
        url = spec.get("http") or spec["https"]
        ctx = None
        if "https" in spec:
            # a broker's certificate is of its own site CA and names the LAN address, not
            # loopback: the chain is checked against that CA, the name is not
            ctx = ssl.create_default_context(cafile=spec["ca"])
            ctx.check_hostname = False
            # the site CA's certificates carry no Authority Key Identifier, which the strict
            # RFC 5280 mode of Python 3.13 and later refuses
            ctx.verify_flags &= ~ssl.VERIFY_X509_STRICT
        with urllib.request.urlopen(url, timeout=TIMEOUT_S, context=ctx) as r:
            return None if r.status == 200 else f"HTTP {r.status}"
    except Exception as e:  # noqa: BLE001 - every failure is the answer
        return str(e)[:60] or type(e).__name__


def mem_total_mb():
    with open("/proc/meminfo", encoding="utf-8") as f:
        for line in f:
            if line.startswith("MemTotal:"):
                return int(line.split()[1]) // 1024
    return 0


def mem_available_mb():
    with open("/proc/meminfo", encoding="utf-8") as f:
        for line in f:
            if line.startswith("MemAvailable:"):
                return int(line.split()[1]) // 1024
    return 0


def survey(m):
    rows = []
    for c in m["components"]:
        s = unit_state(c["unit"])
        up = s["active"] == "active"
        rows.append({**c, **{"state": s["active"], "enabled": s["enabled"], "now_mb": s["mem_mb"],
                             "restarts": s["restarts"],
                             "fails": check(c.get("check")) if up else None}})
    return rows


def running_profiles(rows):
    return sorted({r["profile"] for r in rows if r["state"] == "active"})


def cmd_status(m, args):
    rows = survey(m)
    on = running_profiles(rows)
    bad = [r for r in rows if r["profile"] in on and (r["state"] != "active" or r["fails"])]
    over = [r for r in rows if r["now_mb"] is not None and r["now_mb"] > r["mem_mb"]]
    st = os.statvfs("/")
    host = {"mem_total_mb": mem_total_mb(), "mem_available_mb": mem_available_mb(),
            "disk_free_mb": st.f_bavail * st.f_frsize // (1 << 20), "profiles_up": on}
    if args.json:
        print(json.dumps({"host": host, "components": rows, "failed": [r["id"] for r in bad],
                          "over_budget": [r["id"] for r in over]}, ensure_ascii=False))
        return 1 if bad else 0
    print(f"{'component':<18}{'profile':<8}{'state':<10}{'MB now/budget':<15}check")
    for r in rows:
        now = "-" if r["now_mb"] is None else str(r["now_mb"])
        mark = " !" if r in over else ""
        chk = "" if r["state"] != "active" else ("ok" if not r["fails"] else "FAIL " + r["fails"])
        if "check" not in r and r["state"] == "active":
            chk = "-"
        print(f"{r['id']:<18}{r['profile']:<8}{r['state']:<10}{now + '/' + str(r['mem_mb']) + mark:<15}{chk}")
    print(f"\nprofiles up: {', '.join(on) or 'none'}   memory available {host['mem_available_mb']} of "
          f"{host['mem_total_mb']} MB   disk free {host['disk_free_mb']} MB")
    if over:
        print("over budget: " + ", ".join(r["id"] for r in over))
    if bad:
        print("FAILED: " + ", ".join(r["id"] for r in bad))
    return 1 if bad else 0


def budgets(m):
    return {p: sum(c["mem_mb"] for c in m["components"] if c["profile"] == p) for p in m["profiles"]}


def cmd_budget(m, _args):
    rows = survey(m)
    on = running_profiles(rows)
    b = budgets(m)
    limit = mem_total_mb() - m["host"]["reserve_mb"]
    for p, text in m["profiles"].items():
        print(f"{p:<6}{b[p]:>6} MB  {'up  ' if p in on else 'down'}  {text}")
    print(f"\nup now {sum(b[p] for p in on)} MB, every profile {sum(b.values())} MB, "
          f"limit {limit} MB (memory less {m['host']['reserve_mb']} MB for the system)")
    return 0


def systemctl(*a):
    return subprocess.run(["systemctl", *a], check=False).returncode


def cmd_up(m, args):
    if args.profile not in m["profiles"]:
        sys.exit(f"no profile {args.profile}: {', '.join(m['profiles'])}")
    rows = survey(m)
    on = set(running_profiles(rows)) | {args.profile}
    b = budgets(m)
    need, limit = sum(b[p] for p in on), mem_total_mb() - m["host"]["reserve_mb"]
    if need > limit and not args.force:
        sys.exit(f"refused: {', '.join(sorted(on))} need {need} MB, the limit is {limit} MB; "
                 f"stop a profile first (standctl down <profile>) or pass --force")
    units = [c["unit"] for c in m["components"] if c["profile"] == args.profile]
    return systemctl("enable", "--now", *units)


def cmd_down(m, args):
    if args.profile not in m["profiles"]:
        sys.exit(f"no profile {args.profile}: {', '.join(m['profiles'])}")
    units = [c["unit"] for c in m["components"] if c["profile"] == args.profile]
    return systemctl("disable", "--now", *units)


def main():
    ap = argparse.ArgumentParser(description="The test stand of a board, by its manifest.")
    ap.add_argument("--manifest", default=os.path.join(HERE, "stand.json"))
    sub = ap.add_subparsers(dest="cmd", required=True)
    s = sub.add_parser("status")
    s.add_argument("--json", action="store_true")
    sub.add_parser("budget")
    u = sub.add_parser("up")
    u.add_argument("profile")
    u.add_argument("--force", action="store_true")
    d = sub.add_parser("down")
    d.add_argument("profile")
    args = ap.parse_args()
    m = load(args.manifest)
    sys.exit({"status": cmd_status, "budget": cmd_budget, "up": cmd_up, "down": cmd_down}[args.cmd](m, args))


if __name__ == "__main__":
    main()
