#!/usr/bin/env python3
"""Start the server of a packed `.mcpb` and compare its tools with the manifest's.

    python3 packaging/claude-desktop/check.py dist/claude-desktop/wyrm-mcp-0.4.3-linux-x64.mcpb

The settings name a gateway nobody listens on: the server logs in at the first tool call, so it
starts and lists its tools without one. A second start has the Studio settings filled in, with
no Studio there: the broker's tools stay, and `studio_status` is beside them to say so.
"""

import json
import os
import pathlib
import subprocess
import sys
import tempfile
import zipfile


STUDIO = {"WYRM_STUDIO": "http://127.0.0.1:9/mcp", "WYRM_STUDIO_TOKEN": "unused"}


def ask(server: pathlib.Path, more: dict[str, str]) -> list[dict]:
    env = dict(
        os.environ,
        WYR_GATEWAY="http://127.0.0.1:9",
        WYR_GATEWAY_USER="nobody",
        WYR_GATEWAY_PASSWORD="unused",
        RUST_LOG="error",
        **more,
    )
    info = {"name": "check", "version": "0"}
    hello = {"protocolVersion": "2025-11-25", "capabilities": {}, "clientInfo": info}
    p = subprocess.Popen([str(server)], stdin=subprocess.PIPE, stdout=subprocess.PIPE, env=env)
    try:

        def send(message: dict) -> None:
            p.stdin.write(json.dumps({"jsonrpc": "2.0", **message}).encode() + b"\n")
            p.stdin.flush()

        def answer(n: int) -> dict:
            for line in p.stdout:
                m = json.loads(line)
                if m.get("id") == n:
                    return m["result"]
            sys.exit("the server ended without an answer")

        send({"id": 1, "method": "initialize", "params": hello})
        print(answer(1)["serverInfo"])
        send({"method": "notifications/initialized"})
        send({"id": 2, "method": "tools/list"})
        return answer(2)["tools"]
    finally:
        p.kill()
        p.wait()


def main() -> None:
    with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as d:
        with zipfile.ZipFile(sys.argv[1]) as z:
            z.extractall(d)
        manifest = json.loads(pathlib.Path(d, "manifest.json").read_text(encoding="utf-8"))
        server = next(pathlib.Path(d, "server").iterdir())
        server.chmod(0o755)
        tools = ask(server, {})
        with_studio = ask(server, STUDIO)
    served = sorted(t["name"] for t in tools)
    listed = sorted(t["name"] for t in manifest["tools"])
    if served != listed:
        sys.exit(f"the server has {served}, the manifest {listed}")
    beside = sorted(t["name"] for t in with_studio)
    if beside != sorted([*listed, "studio_status"]):
        sys.exit(f"with the Studio settings filled in the server has {beside}")
    if bare := [t["name"] for t in [*tools, *with_studio] if not t.get("title")]:
        sys.exit(f"no title: {bare}")
    print(f"{sys.argv[1]}: {len(tools)} tools")


if __name__ == "__main__":
    main()
