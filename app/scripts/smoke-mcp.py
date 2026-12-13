#!/usr/bin/env python3
"""Starts `apply-nook-mcp stdio` with pipes, as an AI client does, and completes the MCP
handshake. Uses a throw-away data folder, so no database or service is touched.

    python3 scripts/smoke-mcp.py path/to/apply-nook-mcp
"""
import json
import os
import subprocess
import sys
import tempfile

with tempfile.TemporaryDirectory() as data:
    request = {
        "jsonrpc": "2.0",
        "id": 1,
        "method": "initialize",
        "params": {"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "smoke", "version": "1"}},
    }
    process = subprocess.Popen(
        [sys.argv[1], "stdio", "--token", "smoke"],
        stdin=subprocess.PIPE,
        stdout=subprocess.PIPE,
        env={**os.environ, "APPLY_NOOK_DATA_DIR": data},
    )
    try:
        out, _ = process.communicate((json.dumps(request) + "\n").encode(), timeout=30)
    except subprocess.TimeoutExpired:
        process.kill()
        sys.exit("smoke: no answer in 30 s")

lines = out.decode().splitlines()
answer = json.loads(lines[0]) if lines else {}
if answer.get("id") != 1 or "serverInfo" not in answer.get("result", {}):
    sys.exit(f"smoke: unexpected answer: {out[:500]!r}")
print("smoke: ok,", answer["result"]["serverInfo"])
