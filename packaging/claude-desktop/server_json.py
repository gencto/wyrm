#!/usr/bin/env python3
"""Write `server.json`, the entry of a release in the MCP Registry (registry.modelcontextprotocol.io).

    python3 packaging/claude-desktop/server_json.py --files out \
        --base-url https://github.com/gencto/wyrm/releases/download/mcp-v0.4.3 > server.json

One package per `.mcpb` in --files, each with its URL and SHA-256 (a client checks the hash before
it installs). The version is the workspace's. The name belongs to the GitHub account that publishes.
"""

import argparse
import hashlib
import json
import pathlib
import sys

from pack import workspace_version

SCHEMA = "https://static.modelcontextprotocol.io/schemas/2025-12-11/server.schema.json"
SYSTEMS = ("macos-universal", "windows-x64", "linux-x64", "linux-arm64")


def main() -> None:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--files", required=True, type=pathlib.Path, help="the directory of .mcpb files")
    ap.add_argument("--base-url", required=True, help="where the release serves them")
    a = ap.parse_args()

    version = workspace_version()
    packages = []
    for system in SYSTEMS:
        f = a.files / f"wyrm-mcp-{version}-{system}.mcpb"
        if not f.is_file():
            sys.exit(f"{f}: no such file")
        packages.append(
            {
                "registryType": "mcpb",
                "identifier": f"{a.base_url.rstrip('/')}/{f.name}",
                "fileSha256": hashlib.sha256(f.read_bytes()).hexdigest(),
                "transport": {"type": "stdio"},
            }
        )
    server = {
        "$schema": SCHEMA,
        "name": "io.github.gencto/wyrm",
        "title": "WYRM",
        # at most 100 characters
        "description": "Read and operate a WYRM IoT broker network: devices, values, history, actions, dataflows",
        "version": version,
        "repository": {
            "url": "https://github.com/gencto/wyrm",
            "source": "github",
            "subfolder": "tools/wyrm-mcp",
        },
        "websiteUrl": "https://github.com/gencto/wyrm/blob/main/docs/claude.md",
        "packages": packages,
    }
    json.dump(server, sys.stdout, indent=2)
    print()


if __name__ == "__main__":
    main()
