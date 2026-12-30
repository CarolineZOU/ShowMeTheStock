# -*- coding: utf-8 -*-
"""通达信 MCP 通用客户端（个人注册认证，可选 provider）。

只做通用 JSON-RPC 调用，不内置任何账号/Token；所有凭据从环境变量读取：

  TDX_MCP_URL      默认 http://127.0.0.1:8765/mcp
  TDX_MCP_TOKEN    个人授权 Token（Authorization: Bearer ...）
  TDX_MCP_TOOL     取行情 tool 名，默认 get_quote
  TDX_MCP_ARG      code 参数名，默认 code
  TDX_MCP_TIMEOUT  超时秒数，默认 8

用法：
  python tdx_mcp.py --probe
  python tdx_mcp.py --quote 000001
  python tdx_mcp.py --quote 000001 --out state/tdx_quote.json

不同 MCP Server 的 tool 名/参数不同，先 --probe 查看 tools/list 再配置。
"""
from __future__ import annotations

import argparse
import json
import os
import sys
import urllib.request
from pathlib import Path

URL = os.environ.get("TDX_MCP_URL", "http://127.0.0.1:8765/mcp")
TOKEN = os.environ.get("TDX_MCP_TOKEN", "")
TOOL = os.environ.get("TDX_MCP_TOOL", "get_quote")
ARG = os.environ.get("TDX_MCP_ARG", "code")
TIMEOUT = float(os.environ.get("TDX_MCP_TIMEOUT", "8"))

_session = ""


def _headers() -> dict:
    h = {"Content-Type": "application/json", "Accept": "application/json"}
    if TOKEN:
        h["Authorization"] = f"Bearer {TOKEN}"
    if _session:
        h["Mcp-Session-Id"] = _session
    return h


def rpc(method: str, params: dict | None = None, req_id: int = 1) -> dict:
    global _session
    payload = {"jsonrpc": "2.0", "id": req_id, "method": method}
    if params is not None:
        payload["params"] = params
    req = urllib.request.Request(
        URL,
        data=json.dumps(payload).encode("utf-8"),
        headers=_headers(),
        method="POST",
    )
    with urllib.request.urlopen(req, timeout=TIMEOUT) as resp:
        sid = resp.headers.get("Mcp-Session-Id")
        if sid:
            _session = sid
        raw = resp.read().decode("utf-8", "ignore")
    data = json.loads(raw)
    if "error" in data:
        raise RuntimeError(f"MCP error: {data['error']}")
    return data.get("result", data)


def initialize() -> dict:
    return rpc(
        "initialize",
        {
            "protocolVersion": "2025-06-18",
            "capabilities": {},
            "clientInfo": {"name": "showmethestock-tdx", "version": "0.1.0"},
        },
    )


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--probe", action="store_true", help="列出 MCP tools")
    ap.add_argument("--quote", help="证券代码，例如 000001")
    ap.add_argument("--out", help="把结果写入文件")
    a = ap.parse_args()

    try:
        initialize()
        if a.probe:
            result = rpc("tools/list", {})
            print(json.dumps(result, ensure_ascii=False, indent=1))
            return 0
        if not a.quote:
            ap.print_help()
            return 2
        result = rpc("tools/call", {"name": TOOL, "arguments": {ARG: a.quote}}, req_id=2)
    except Exception as e:  # noqa: BLE001 - CLI 需要把错误原样给用户
        print(f"tdx_mcp: {e}", file=sys.stderr)
        return 1

    text = json.dumps(result, ensure_ascii=False, indent=1)
    print(text)
    if a.out:
        Path(a.out).parent.mkdir(parents=True, exist_ok=True)
        Path(a.out).write_text(text, encoding="utf-8")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
