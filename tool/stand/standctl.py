#!/usr/bin/env python3
"""standctl: the test stand on a board, kept by one manifest (tool/stand/README.md).

Runs on the board as root, Python standard library only:

    standctl status [--json]      every component: unit state, memory against its budget, check
    standctl up <profile>         start and enable a profile, if its budget fits the memory
    standctl down <profile>       stop and disable a profile
    standctl budget               budgets per profile against the memory of the host
    standctl test [case…]         run test cases of cases.json (none named: all) and record each result
    standctl results              the last result of every case and its count of runs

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


def binary_version(path):
    """`<version> <first 12 hex of the SHA-256>` of a broker binary, so a result names what ran.

    The binary is read, never run: this tool is root and the broker's own user may write the
    file. The version is the name of the directory the path resolves to (`versions/<v>` of a
    release layout, `main` of a build from main).
    """
    import hashlib
    try:
        real = os.path.realpath(path)
        h = hashlib.sha256()
        with open(real, "rb") as f:
            for part in iter(lambda: f.read(1 << 20), b""):
                h.update(part)
        return f"{os.path.basename(os.path.dirname(real))} {h.hexdigest()[:12]}"
    except OSError as e:
        return f"? ({e.strerror})"


def admin_env(m):
    env = dict(os.environ)
    with open(m["host"]["admin_env"], encoding="utf-8") as f:
        for line in f:
            k, _, v = line.strip().partition("=")
            if k == "WYRM_GATEWAY_ADMIN_PASSWORD":
                env["WYR_GATEWAY_PASSWORD"] = v
    return env


def load_cases(path):
    with open(path, encoding="utf-8") as f:
        c = json.load(f)
    if c.get("format") != "wyrm-stand-cases/1":
        sys.exit(f"{path}: format is not wyrm-stand-cases/1")
    return c["cases"]


def run_case(m, case, by_id):
    """(result, seconds, last lines of the output)."""
    import time
    env, timeout = dict(os.environ), case.get("timeout_s", 300)
    if case["kind"] == "probe":
        site = by_id[case["site"]]
        cmd = [m["host"]["wyr"], "probe", "--site", case["site"],
               "--gateway", f"https://{m['host']['address']}:{site['gateway_port']}",
               "--gateway-ca", site["check"]["ca"]]
        cmd += ["--file", os.path.join(HERE, case["file"])] if "file" in case else [case["scenario"]]
        env = admin_env(m)
    else:
        cmd = ["/bin/sh", "-c", case["cmd"]]
    t0 = time.monotonic()
    try:
        r = subprocess.run(cmd, capture_output=True, text=True, timeout=timeout, env=env,
                           cwd="/tmp", check=False)
        out, ok = (r.stdout + r.stderr), r.returncode == 0
    except subprocess.TimeoutExpired as e:
        out, ok = f"{e.stdout or ''}\nno end in {timeout} s", False
    lines = out.strip().splitlines()
    secs = round(time.monotonic() - t0, 1)
    if case["kind"] == "probe" and ok:
        # a scenario whose first `require` is absent skips every step and still ends with 0:
        # nothing was tested, so it is no pass
        absent = [line.strip() for line in lines if "does not apply here" in line]
        if absent:
            return "skipped", secs, absent[:1]
        if not any(" ok, 0 failed, 0 skipped" in line for line in lines):
            return "fail", secs, [line for line in lines if " ok, " in line][:1] or lines[-6:]
    return ("pass" if ok else "fail"), secs, lines[-6:]


def cmd_test(m, args):
    import datetime
    cases = load_cases(os.path.join(HERE, "cases.json"))
    known = {c["id"] for c in cases}
    for name in args.cases:
        if name not in known:
            sys.exit(f"no case {name}: {', '.join(sorted(known))}")
    by_id = {c["id"]: c for c in m["components"]}
    on = set(running_profiles(survey(m)))
    os.makedirs(m["host"]["results"], mode=0o700, exist_ok=True)
    failed = 0
    for case in cases:
        if args.cases and case["id"] not in args.cases:
            continue
        now = datetime.datetime.now(datetime.timezone.utc)
        missing = [p for p in case.get("needs", []) if p not in on]
        if missing:
            result, secs, tail = "skipped", 0, ["profile down: " + ", ".join(missing)]
        else:
            result, secs, tail = run_case(m, case, by_id)
        site = by_id.get(case.get("site", "pi"), {})
        row = {"t": now.strftime("%Y-%m-%dT%H:%M:%SZ"), "case": case["id"], "result": result,
               "seconds": secs, "broker": binary_version(site["binary"]) if "binary" in site else None,
               "tail": [line[:300] for line in tail]}
        with open(os.path.join(m["host"]["results"], now.strftime("%Y-%m-%d") + ".jsonl"), "a",
                  encoding="utf-8") as f:
            f.write(json.dumps(row, ensure_ascii=False) + "\n")
        failed += result == "fail"
        print(f"{result:<8}{case['id']:<26}{secs:>7} s  {tail[-1][:90] if result != 'pass' and tail else ''}",
              flush=True)
    return 1 if failed else 0


def cmd_results(m, _args):
    last, runs = {}, {}
    d = m["host"]["results"]
    for name in sorted(os.listdir(d)) if os.path.isdir(d) else []:
        # `max_load.py` and people keep their files here too
        if not (name.endswith(".jsonl") and name[:4].isdigit()):
            continue
        with open(os.path.join(d, name), encoding="utf-8") as f:
            for line in f:
                r = json.loads(line)
                last[r["case"]] = r
                n = runs.setdefault(r["case"], {"pass": 0, "fail": 0, "skipped": 0})
                n[r["result"]] += 1
    print(f"{'case':<26}{'last':<9}{'when (UTC)':<22}{'broker':<22}pass/fail/skipped")
    for case in load_cases(os.path.join(HERE, "cases.json")):
        r, n = last.get(case["id"]), runs.get(case["id"], {"pass": 0, "fail": 0, "skipped": 0})
        if r is None:
            print(f"{case['id']:<26}{'never':<9}")
            continue
        print(f"{case['id']:<26}{r['result']:<9}{r['t']:<22}{r['broker'] or '-':<22}"
              f"{n['pass']}/{n['fail']}/{n['skipped']}")
    return 1 if any(r["result"] == "fail" for r in last.values()) else 0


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
    t = sub.add_parser("test")
    t.add_argument("cases", nargs="*")
    sub.add_parser("results")
    args = ap.parse_args()
    m = load(args.manifest)
    sys.exit({"status": cmd_status, "budget": cmd_budget, "up": cmd_up, "down": cmd_down,
              "test": cmd_test, "results": cmd_results}[args.cmd](m, args))


if __name__ == "__main__":
    main()
