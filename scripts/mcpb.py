#!/usr/bin/env python3
"""MCP bundle (.mcpb) of 1studio-cli for Claude Desktop: one file per platform, installed by opening it.

  scripts/mcpb.py --version 0.19.0 --cli dist/1studio-cli-0.19.0-linux-x86_64-musl \\
                  --os linux --arch x86_64 --tools tools.json --out dist
  scripts/mcpb.py --tools-from dist/1studio-cli-0.19.0-linux-x86_64-musl > tools.json

The bundle is a zip: manifest.json (MCP bundle manifest 0.3), server/1studio-cli[.exe] (runs `1studio-cli mcp`),
icon.png, LICENSE, NOTICE.md, README.md. The tool list in the manifest is taken from the server itself
(`--tools-from` asks a runnable 1studio-cli over the MCP protocol), so it never drifts from the code.
Fixed file dates: the same input gives the same bundle. Only the Python standard library is used.
"""
import argparse
import json
import os
import subprocess
import sys
import tempfile
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
REPO = "https://github.com/adxamjon97/1studio"
DESC = "1C:Enterprise tools without the 1C platform: converter, BSL checks, .1CD reader, MCP server"
# the program carries BSL checks ported under LGPL-3.0-or-later and EPL-2.0, see NOTICE.md
LICENSE = "MIT AND LGPL-3.0-or-later AND EPL-2.0"
# release file names use linux/windows/macos, MCP bundles use Node's platform names
PLATFORM = {"linux": "linux", "windows": "win32", "macos": "darwin"}
DATE = (2026, 1, 1, 0, 0, 0)


def tools_from(cli):
    """Names and descriptions of the tools, as `tools/list` of `<cli> mcp` gives them."""
    msgs = [
        {"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {
            "protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "mcpb.py", "version": "0"}}},
        {"jsonrpc": "2.0", "method": "notifications/initialized"},
        {"jsonrpc": "2.0", "id": 2, "method": "tools/list"},
    ]
    with tempfile.TemporaryDirectory() as work:
        p = subprocess.Popen([str(cli), "mcp"], stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                             stderr=subprocess.DEVNULL, text=True, env={**os.environ, "ONEC_WORK": work})
        try:
            p.stdin.write("".join(json.dumps(m) + "\n" for m in msgs))
            p.stdin.flush()
            for line in p.stdout:
                r = json.loads(line)
                if r.get("id") == 2:
                    tools = r["result"]["tools"]
                    break
            else:
                sys.exit(f"{cli} mcp gave no tools/list answer")
        finally:
            p.stdin.close()
            p.wait(timeout=30)
    return sorted(({"name": t["name"], "description": t.get("description", "")} for t in tools),
                  key=lambda t: t["name"])


def manifest(version, os_name, tools):
    exe = "server/1studio-cli" + (".exe" if os_name == "windows" else "")
    return {
        "manifest_version": "0.3",
        "name": "1studio",
        "display_name": "1Studio",
        "version": version,
        "description": DESC,
        "author": {"name": "adxamjon97", "url": "https://github.com/adxamjon97"},
        "repository": {"type": "git", "url": REPO},
        "homepage": REPO,
        "support": f"{REPO}/issues",
        "license": LICENSE,
        "icon": "icon.png",
        "server": {"type": "binary", "entry_point": exe,
                   "mcp_config": {"command": "${__dirname}/" + exe, "args": ["mcp"]}},
        "tools": tools,
        "keywords": ["1c", "bsl", "edt", "1cd"],
        "compatibility": {"platforms": [PLATFORM[os_name]]},
    }


def bundle(version, cli, os_name, arch, tools, out):
    """Writes `1studio-mcp-<version>-<os>-<arch>.mcpb` into `out` and returns its path."""
    man = manifest(version, os_name, tools)
    out.mkdir(parents=True, exist_ok=True)
    path = out / f"1studio-mcp-{version}-{os_name}-{arch}.mcpb"
    with zipfile.ZipFile(path, "w", zipfile.ZIP_DEFLATED) as z:
        def add(name, data, mode=0o644):
            i = zipfile.ZipInfo(name, DATE)
            i.external_attr = mode << 16
            i.compress_type = zipfile.ZIP_DEFLATED
            z.writestr(i, data)
        add("manifest.json", json.dumps(man, indent=2, ensure_ascii=False) + "\n")
        add(man["server"]["entry_point"], Path(cli).read_bytes(), 0o755)
        add("icon.png", (ROOT / "assets/icon-256.png").read_bytes())
        for f in ("LICENSE", "NOTICE.md", "README.md"):
            add(f, (ROOT / f).read_bytes())
    return path


def main():
    a = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    a.add_argument("--tools-from", metavar="CLI", help="print the tool list of a runnable 1studio-cli and stop")
    a.add_argument("--version")
    a.add_argument("--cli", help="the 1studio-cli binary of the platform")
    a.add_argument("--os", choices=sorted(PLATFORM))
    a.add_argument("--arch", choices=["x86_64", "aarch64"])
    a.add_argument("--tools", help="tool list (JSON, from --tools-from); default: ask --cli itself")
    a.add_argument("--out", default="dist")
    o = a.parse_args()
    if o.tools_from:
        json.dump(tools_from(o.tools_from), sys.stdout, indent=1, ensure_ascii=False)
        print()
        return
    if not (o.version and o.cli and o.os and o.arch):
        a.error("--version, --cli, --os and --arch are needed")
    tools = json.loads(Path(o.tools).read_text()) if o.tools else tools_from(o.cli)
    if not tools:
        sys.exit("empty tool list")
    print(bundle(o.version, o.cli, o.os, o.arch, tools, Path(o.out)))


if __name__ == "__main__":
    main()
