# -*- coding: utf-8 -*-
"""Futu OpenD 日 K 拉数器（个人注册用户，可选 provider）。

前置：
  - Futu OpenD 已启动并登录（默认 127.0.0.1:11111）
  - pip install futu-api

输入：<OUT>/futu_codes.json {"codes": [...]}
输出：<OUT>/futu_klines.json {code: [{date, amount, turnover_rate}, ...]}

OUT 优先取 WB1_HOST_OUT_DIR，否则 <repo>/state。
OpenD 不可用时直接报错退出，由上游降级到腾讯/新浪。
"""
from __future__ import annotations

import json
import os
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
OUT = Path(os.environ.get("WB1_HOST_OUT_DIR", str(ROOT / "state")))
HOST = os.environ.get("FUTU_OPEND_HOST", "127.0.0.1")
PORT = int(os.environ.get("FUTU_OPEND_PORT", "11111"))

codes = []
codes_file = OUT / "futu_codes.json"
if codes_file.exists():
    codes = json.loads(codes_file.read_text(encoding="utf-8")).get("codes", [])

if not codes:
    print(f"futu: no codes in {codes_file}", file=sys.stderr)
    sys.exit(0)

try:
    from futu import OpenQuoteContext, KLType, AuType, KL_FIELD
except ImportError:
    print("futu-api 未安装：pip install futu-api", file=sys.stderr)
    sys.exit(1)

qctx = OpenQuoteContext(host=HOST, port=PORT)
out, fail = {}, []
try:
    for code in codes:
        code = str(code).zfill(6)
        sym = ("SH." if code[0] in "569" else "SZ.") + code
        ret, data, _ = qctx.request_history_kline(
            sym, ktype=KLType.K_DAY, autype=AuType.QFQ, max_count=600, fields=[KL_FIELD.ALL]
        )
        if ret != 0:
            fail.append(code)
            continue
        out[code] = [
            {
                "date": str(r.time_key)[:10],
                "amount": float(r.turnover),
                "turnover_rate": float(r.turnover_rate)
                if r.turnover_rate == r.turnover_rate
                else None,
            }
            for r in data.itertuples()
        ]
finally:
    qctx.close()

OUT.mkdir(parents=True, exist_ok=True)
(OUT / "futu_klines.json").write_text(
    json.dumps(out, ensure_ascii=False), encoding="utf-8"
)
print("futu_fetch done:", len(out), "只", ("失败:" + ",".join(fail)) if fail else "")
