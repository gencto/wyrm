#!/usr/bin/env python3
"""How much one broker of the board carries: every link at its hardest settings.

`run` (root, on the board) stops broker `pi`, starts a broker of its own per case (site `max`,
data in a temporary directory, one link), measures it and starts `pi` again:

- `settle`: the CPU of every 5 s from the start on, until it is steady;
- `cpu`: wyrmd in % of one core with nobody reading; `sims_cpu`: the simulators beside it;
- `requests_s`, `errors`: what the link asked its devices, and what failed, in that time;
- `read_s`: the same broker while one gateway client watches the link: samples it received;
- `cpu_read`: wyrmd with that client; `rss_mib`: its memory;
- `link_procs`, `links_cpu`, `links_rss_mib`: the links that run as processes of their own
  (ADR 0083), their CPU in the time of `cpu` and their memory (resident, shared pages counted
  in each).

A link publishes a value only when it changed, so half of the points of a link read an address
that moves. A case `a+b` runs links together, `all` every one. One reader falls behind when the
board is full, so `read_s` of such a case says little. With `+dql` one stored DQL query follows
every number of the broker, and `dql_ms` is how long an action of that link takes meanwhile
(`busy`: refused, its event queue is full). `connections <link>` prints the
connections of a case as JSON (for `pi`'s own file).
"""
import json, os, pathlib, secrets, shutil, subprocess, sys, tempfile, threading, time, urllib.request

GATEWAY, ZENOH = 8480, 7480
BIN = pathlib.Path("/opt/wyrm-stand/bin")
AGENT = BIN / "wyrm-agent"
RESULTS = pathlib.Path("/var/lib/stand-results")


def points(n, moving, still=None, **more):
    """n points: every second one reads the moving address, the others `still(i)`."""
    out = {}
    for i in range(n):
        own = moving if still is None or i % 2 == 0 else still(i // 2)
        out[f"p{i:04}"] = {**own, **more}
    return out


def modbus():
    pts = points(100, {"table": "holding", "addr": 0, "dtype": "u16"},
                 lambda i: {"table": "holding", "addr": 100 + i, "dtype": "u16"}, poll_s=0.1)
    return {f"max{c}": {"host": "127.0.0.1", "port": 5020, "devices": {
        f"unit{u}": {"unit": u, "ping": "none", "points": pts} for u in range(1, 6)}} for c in range(4)}


def s7():
    pts = points(250, {"address": "DB1.DBW0:INT"}, lambda i: {"address": f"DB1.DBW{100 + 2 * i}:INT"}, poll_s=0.1)
    return {f"max{c}": {"host": "127.0.0.1", "port": 10102, "rack": 0, "slot": 1,
                        "devices": {"cpu": {"points": pts}}} for c in range(2)}


def opcua():
    ns = "urn:wyrm:opcua-sim:data"
    pts = points(1000, {"node_id": "s=Line1.Double"}, poll_s=0.1)
    return {"max0": {"endpoint": "opc.tcp://127.0.0.1:4840/", "devices": {
        "sub": {"namespace_uri": ns, "subscribe": True, "publish_ms": 100, "points": pts}}}}


def bacnet():
    pts = points(500, {"object_type": "analog_input", "instance": 1},
                 lambda i: {"object_type": "analog_input", "instance": 100 + i}, poll_s=0.5)
    return {"max0": {"bind_host": "127.0.0.1", "bind_port": 47820, "broadcast": "127.0.0.1:47819",
                     "devices": {"ahu": {"instance": 1235, "address": "127.0.0.1:47819", "points": pts}}}}


def snmp():
    pts = points(500, {"oid": "1.3.6.1.2.1.31.1.1.1.6.1"}, lambda i: {"oid": "1.3.6.1.2.1.1.3.0"}, poll_s=0.5)
    return {"max0": {"kind": "snmp_v2c", "host": "127.0.0.1", "port": 1161, "community": "public",
                     "devices": {"switch": {"points": pts}}}}


def enip():
    pts = points(500, {"tag": "Counter"}, lambda i: {"tag": f"Levels[{i % 10}]"}, poll_s=0.1)
    return {"max0": {"host": "127.0.0.1", "port": 44818, "devices": {"logix": {"route": "1,0", "points": pts}}}}


def http():
    pts = points(25, {"path": "$.meter.power"}, lambda i: {"path": '$.items[?(@.id=="b")].v'}, poll_s=0.5)
    return {"max0": {"base_url": "http://127.0.0.1:18090/api", "rate_limit": 1000.0,
                     "devices": {f"r{d}": {"path": "/data", "points": pts} for d in range(20)}}}


def prometheus():
    pts = points(1000, {"selector": "sim_requests_total", "aggregate": "sum"},
                 lambda i: {"selector": 'sim_temperature_celsius{instance="a"}'})
    return {"max0": {"url": "http://127.0.0.1:19101/metrics", "scrape_s": 1, "devices": {"all": {"points": pts}}}}


def mqtt():
    pts = {f"p{i:04}": {"topic": f"load/line{i // 100}", "format": "json", "pointer": f"/v{i % 100}", "poll_s": 0.1} for i in range(500)}
    return {"max0": {"host": "127.0.0.1", "port": 1883, "devices": {"line": {"points": pts}}}}


def iec104():
    fam = {"single": 1001, "double": 2001, "step": 3001, "normalized": 4001, "scaled": 4101, "float": 4201}
    pts = {f"{t}{i:03}": {"type": t, "ioa": a + i} for t, a in fam.items() for i in range(100)}
    return {"max0": {"kind": "tcp_client", "host": "127.0.0.1", "port": 2414,
                     "devices": {"bay": {"common_address": 1, "gi_s": 5, "points": pts}}}}


def dnp3():
    pts = {f"{t}{i:03}": {"type": t, "index": i, "poll_s": 0.1}
           for t in ("analog_input", "binary_input", "counter") for i in range(200)}
    return {"max0": {"kind": "tcp_client", "host": "127.0.0.1", "port": 20010,
                     "devices": {"rtu": {"outstation_address": 1024, "unsolicited": True, "points": pts}}}}


def dlms():
    pts = points(50, {"obis": "1.0.32.7.0.255", "class_id": 3}, lambda i: {"obis": "1.0.1.8.0.255", "class_id": 3}, poll_s=0.5)
    return {"max0": {"kind": "tcp_connection", "host": "127.0.0.1", "port": 4059, "devices": {"meter": {"points": pts}}}}


def knx():
    pts = points(200, {"address": "1/0/1", "dpt": "9.001"}, lambda i: {"address": "1/1/1", "dpt": "1.001"})
    return {"max0": {"kind": "tunnel_connection", "host": "127.0.0.1", "port": 13671, "devices": {"room": {"points": pts}}}}


def can():
    pts = points(200, {"start_bit": 0, "length": 16, "factor": 0.01}, lambda i: {"view": "count"})
    return {"max0": {"kind": "udp_bridge", "host": "127.0.0.1", "port": 20020, "listen_port": 20021,
                     "devices": {"engine": {"kind": "message", "id": "0x123", "timeout_ms": 2000, "points": pts}}}}


# Simulators the stand has too small: a larger one beside it while the cases run.
SIMS = {
    "bacnet": "wyrm-bacnet-sim --listen 127.0.0.1:47819 --instance 1235 --extra 250",
    "iec104": "wyrm-iec104-sim --listen 127.0.0.1:2414 --ca 1 --points 100",
    "dnp3": "wyrm-dnp3-sim --listen 127.0.0.1:20010 --address 1024 --master 1 --points 200",
    "can": "wyrm-can-sim --listen 127.0.0.1:20020 --peer 127.0.0.1:20021",
}
LINKS = {f.__name__: f for f in (modbus, s7, opcua, bacnet, snmp, enip, http, prometheus, mqtt, iec104, dnp3, dlms, knx, can)}
MOCK = {"mock-1k": (1000, 1), "mock-10k": (1000, 10), "mock-20k": (2000, 10), "mock-50k": (5000, 10), "mock-wide": (10000, 1)}


def links_of(case):
    if "+" in case:
        return {k: v for c in case.split("+") for k, v in links_of(c).items()}
    if case in MOCK:
        n, hz = MOCK[case]
        return {"mock": {"driver": "mock", "params": {"points": n, "rate_hz": hz, "depth": 0, "fanout": 1}}}
    names = LINKS if case == "all" else [case]
    out = {n: {"driver": n, "params": {"connections": LINKS[n]()}} for n in names}
    if case == "all":
        out.update(links_of("mock-10k"))
    return out


def count(links):
    n = 0
    for l in links.values():
        n += l["params"].get("points", 0)
        for c in l["params"].get("connections", {}).values():
            n += sum(len(d["points"]) for d in c["devices"].values())
    return n


def feed(stop):
    """Five topics of 100 values, 10 messages a second each."""
    import paho.mqtt.client as paho
    c = paho.Client(paho.CallbackAPIVersion.VERSION2)
    c.connect("127.0.0.1", 1883)
    c.loop_start()
    n = 0
    while not stop.wait(0.1):
        n += 1
        body = json.dumps({f"v{i}": n + i for i in range(100)})
        for t in range(5):
            c.publish(f"load/line{t}", body)
    c.loop_stop()


HZ = os.sysconf("SC_CLK_TCK")


def ticks(pid):
    f = pathlib.Path(f"/proc/{pid}/stat").read_text().rsplit(")", 1)[1].split()
    return int(f[11]) + int(f[12])


def sims():
    out = []
    for p in pathlib.Path("/proc").glob("[0-9]*/comm"):
        try:
            if p.read_text().startswith("wyrm-") and "-sim" in p.parent.joinpath("cmdline").read_text():
                out.append(p.parent.name)
        except OSError:
            pass
    return out


def children(pid):
    """The processes the broker started: its links that run as processes (ADR 0083)."""
    out = []
    for p in pathlib.Path("/proc").glob("[0-9]*/stat"):
        try:
            if p.read_text().rsplit(")", 1)[1].split()[1] == str(pid):
                out.append(p.parent.name)
        except OSError:
            pass
    return out


def rss(pid):
    try:
        return next(int(l.split()[1]) for l in pathlib.Path(f"/proc/{pid}/status").read_text().splitlines() if l.startswith("VmRSS")) // 1024
    except (OSError, StopIteration):
        return 0


LINKS_CPU = [0.0]


def cpu(pid, seconds, work=None):
    """% of one core of wyrmd and of the simulators, and what `work` returned. The CPU of the
    broker's link processes in the same time goes to `LINKS_CPU`."""
    ids, own = sims(), children(pid)
    a, b, c, t = ticks(pid), sum(map(ticks, ids)), sum(map(ticks, own)), time.monotonic()
    got = work() if work else time.sleep(seconds)
    dt = time.monotonic() - t
    LINKS_CPU[0] = 100 * (sum(map(ticks, own)) - c) / HZ / dt
    return 100 * (ticks(pid) - a) / HZ / dt, 100 * (sum(map(ticks, ids)) - b) / HZ / dt, got


def settle(pid):
    """CPU of every 5 s from the start until two neighbours differ by less than a tenth (≤ 150 s)."""
    out = []
    while len(out) < 30:
        out.append(round(cpu(pid, 5)[0]))
        if len(out) > 1 and abs(out[-1] - out[-2]) <= max(2, out[-1] / 10):
            break
    return out


def watch(pattern, seconds, env):
    keys, total = set(), 0
    p = subprocess.Popen([AGENT, "--gateway", f"http://127.0.0.1:{GATEWAY}", "watch", pattern, "--seconds", str(seconds)],
                         env=env, stdout=subprocess.PIPE, text=True)
    for line in p.stdout:
        key = next((w for w in line.replace('"', " ").replace(",", " ").split() if w.startswith("wy/")), None)
        if key:
            total += 1
            keys.add(key)
    p.wait()
    return total, len(keys)


def counters(links, env):
    """When, and the sums of `requests` and `errors` over the connections (a `~meta` read of one
    of its leaves flushes the counters of a connection)."""
    def agent(verb, key):
        r = subprocess.run([AGENT, "--gateway", f"http://127.0.0.1:{GATEWAY}", verb, key], env=env,
                           capture_output=True, text=True)
        try:
            return json.loads(r.stdout.splitlines()[0]).get("v") or 0
        except (IndexError, ValueError):
            return 0
    nodes = [f"wy/max/downstream/{l}/{c}" for l, d in links.items() for c in d["params"].get("connections", {})]
    for n in nodes:
        agent("meta", f"{n}/requests")
    return time.monotonic(), sum(agent("get", f"{n}/requests") for n in nodes), sum(agent("get", f"{n}/errors") for n in nodes)


def dql(env, action, args):
    """Milliseconds of one action of the DQL link, or what it was refused with."""
    t = time.monotonic()
    r = subprocess.run([AGENT, "--gateway", f"http://127.0.0.1:{GATEWAY}", "invoke", "wy/max/downstream/dql", action,
                        json.dumps(args)], env=env, capture_output=True, text=True)
    return round(1000 * (time.monotonic() - t)) if r.returncode == 0 else "busy" if "busy" in r.stderr + r.stdout else (r.stderr or r.stdout)[-200:].strip()


def case(name, binary, seconds):
    query = "dql" in name.split("+")
    links = links_of("+".join(n for n in name.split("+") if n != "dql"))
    d = pathlib.Path(tempfile.mkdtemp(prefix="wyrm-max-", dir="/var/lib"))
    cfg = d / "wyrmd.json5"
    cfg.write_text(json.dumps({
        "site": "max", "profile": "prod", "data_dir": str(d / "data"), "listen": [f"tcp/127.0.0.1:{ZENOH}"],
        "admin_keys": [], "gateway": {"listen": f"127.0.0.1:{GATEWAY}", "admin_user": "admin"}, "links": links,
        "dql": {"enabled": query}}))
    # the directory and the config stay root's: the broker's user writes only below `data`
    (d / "data").mkdir(mode=0o700)
    shutil.chown(d / "data", "wyrm", "wyrm")
    for path, mode in ((cfg, 0o640), (d, 0o750)):
        shutil.chown(path, "root", "wyrm")
        path.chmod(mode)
    env = {"PATH": os.environ["PATH"], "NO_COLOR": "1", "RUST_LOG": "warn"}
    # a password of this case only: whoever else listens on the port learns nothing of the stand's
    env["WYRM_GATEWAY_ADMIN_PASSWORD"] = env["WYR_GATEWAY_PASSWORD"] = secrets.token_urlsafe(24)
    log = open(RESULTS / f"max-{name}.log", "w", opener=lambda f, flags: os.open(f, flags, 0o600))
    t0 = time.monotonic()
    p = subprocess.Popen([binary, "-c", cfg], env=env, user="wyrm", group="wyrm", extra_groups=[], cwd=d,
                         stdout=log, stderr=log)
    try:
        while True:
            try:
                urllib.request.urlopen(f"http://127.0.0.1:{GATEWAY}/api/info", timeout=1).read()
                break
            except OSError:
                if p.poll() is not None or time.monotonic() - t0 > 60:
                    print(pathlib.Path(log.name).read_text()[-1500:], file=sys.stderr)
                    return {"case": name, "error": "the broker did not start"}
                time.sleep(0.2)
        start = time.monotonic() - t0
        if p.poll() is not None:
            return {"case": name, "error": "the broker ended; another process answers on its port"}
        if query:
            dql(env, "add_query", {"id": "all", "text": "list wy/max/downstream/** | where type == 'number' | subscribe | option max_rows=5000"})
        curve = settle(p.pid)
        t, asked, failed = counters(links, env)
        own, sim, _ = cpu(p.pid, seconds)
        procs, links_cpu = children(p.pid), LINKS_CPU[0]
        t2, asked2, failed2 = counters(links, env)
        took = dql(env, "run", {"text": "list wy/max/downstream/mock"}) if query else "-"
        own2, _, (total, keys) = cpu(p.pid, 0, lambda: watch("wy/max/downstream/**", seconds, env))
        rss = next(int(l.split()[1]) for l in pathlib.Path(f"/proc/{p.pid}/status").read_text().splitlines() if l.startswith("VmRSS"))
        return {"case": name, "dql_ms": took, "points": count(links), "start_s": round(start, 1), "settle": curve, "cpu": round(own), "sims_cpu": round(sim),
                "requests_s": round((asked2 - asked) / (t2 - t), 1), "errors": failed2 - failed,
                "read_s": round((total - keys) / seconds), "cpu_read": round(own2), "rss_mib": rss // 1024,
                "link_procs": len(procs), "links_cpu": round(links_cpu), "links_rss_mib": sum(map(globals()["rss"], procs)),
                "warnings": sum(1 for l in open(log.name) if " WARN " in l or " ERROR " in l)}
    finally:
        p.terminate()
        try:
            p.wait(20)
        except subprocess.TimeoutExpired:
            p.kill()
        log.close()
        shutil.rmtree(d)


def run(binary, names, seconds=8):
    names = names or [*MOCK, *LINKS, "all"]
    RESULTS.mkdir(exist_ok=True)
    was = subprocess.run(["systemctl", "is-active", "-q", "wyrmd"]).returncode == 0
    subprocess.run(["systemctl", "stop", "wyrmd"], check=True)
    extra = [subprocess.Popen([BIN / a.split()[0], *a.split()[1:]], user="wyrm-sim", group="wyrm-sim", extra_groups=[], stdout=subprocess.DEVNULL,
                              stderr=subprocess.DEVNULL) for a in SIMS.values()]
    stop = threading.Event()
    threading.Thread(target=feed, args=(stop,), daemon=True).start()
    head = ("case", "points", "start_s", "settle", "cpu", "sims_cpu", "requests_s", "errors", "read_s", "cpu_read", "rss_mib", "warnings", "dql_ms", "link_procs", "links_cpu", "links_rss_mib")
    print(*head, sep="\t", flush=True)
    try:
        with open(RESULTS / f"max-{time.strftime('%Y-%m-%dT%H%M%SZ', time.gmtime())}.jsonl", "w") as out:
            for n in names:
                r = case(n, binary, seconds)
                out.write(json.dumps(r) + "\n")
                print(*(r.get(h, r.get("error", "-")) for h in head), sep="\t", flush=True)
    finally:
        stop.set()
        for e in extra:
            e.terminate()
        if was:
            subprocess.run(["systemctl", "start", "wyrmd"])


if __name__ == "__main__":
    a = sys.argv[1:]
    if a[:1] == ["connections"]:
        print(json.dumps(LINKS[a[1]]()))
    elif a[:1] == ["run"] and len(a) > 1:
        run(a[1], a[2:])
    else:
        sys.exit("max_load.py run <wyrmd> [case|case+case…] | connections <link>")
