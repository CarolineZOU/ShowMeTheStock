# -*- coding: utf-8 -*-
"""操盘台账：由逐笔成交推算当前持仓、摊薄成本和已实现盈亏"""
import json, io, csv
from datetime import datetime, timezone, timedelta

CST = timezone(timedelta(hours=8))

def now():
    return datetime.now(CST).strftime("%Y-%m-%d %H:%M:%S")

def derive(trades, params):
    """逐笔成交 → 当前持仓（净股数>0）。成本 = 买入摊薄；卖出计已实现盈亏。"""
    by = {}
    for t in trades:
        code = str(t.get("code", "")).zfill(6)
        if not code: continue
        by.setdefault(code, []).append(t)
    out, closed_pnl = {}, 0.0
    for code, ts in by.items():
        buys = [(float(t["price"]), int(t["qty"])) for t in ts if str(t.get("action", "买入")).strip() == "买入"]
        sells = [(float(t["price"]), int(t["qty"])) for t in ts if str(t.get("action", "")).strip() == "卖出"]
        qty = sum(q for _, q in buys) - sum(q for _, q in sells)
        if qty <= 0:
            closed_pnl += sum(pr * q for pr, q in sells) - sum(pr * q for pr, q in buys)
            continue
        avg = sum(pr * q for pr, q in buys) / sum(q for _, q in buys) if buys else 0.0
        realized = sum((pr - avg) * q for pr, q in sells)
        pr = params.get(code, {})
        out[code] = {"name": ts[0].get("name") or code, "code": code, "cost": round(avg, 4),
                     "shares": int(qty), "entry_date": min(t.get("date", "") for t in ts),
                     "stop_loss": float(pr.get("stop_loss") or 0), "stop_paused": bool(pr.get("stop_paused")),
                     "style": pr.get("style", ""), "style_sub": pr.get("style_sub", ""),
                     "peers": pr.get("peers") or [], "thesis": pr.get("thesis", ""),
                     "realized": round(realized, 0)}
    return list(out.values()), round(closed_pnl, 0)

def parse_upload(fname, data: bytes):
    """Excel(xlsx) / CSV → (成交行, 跳过行数)。表头自适应：日期/代码/名称/方向/价格/数量/备注（中英皆可）"""
    rows = []
    COLS = {"date": ["日期", "date", "成交日期", "购入日期"], "code": ["代码", "code", "标的代码"],
            "name": ["名称", "name", "标的"], "action": ["方向", "action", "操作", "类型", "买卖"],
            "price": ["价格", "price", "成交价", "单价"], "qty": ["数量", "qty", "股数", "成交量"],
            "note": ["备注", "note", "说明"]}
    def norm(h):
        h = str(h).strip().lower()
        for k, aliases in COLS.items():
            if h in [a.lower() for a in aliases]: return k
        return None
    if fname.lower().endswith((".xlsx", ".xlsm")):
        import openpyxl
        wb = openpyxl.load_workbook(io.BytesIO(data), read_only=True, data_only=True)
        ws = wb.active
        it = ws.iter_rows(values_only=True)
        header = next(it, None)
        mapping = {i: norm(h) for i, h in enumerate(header or []) if norm(h)}
        for r in it:
            row = {k: r[i] for i, k in mapping.items() if i < len(r) and r[i] not in (None, "")}
            if row.get("code"): rows.append(row)
    else:
        try:
            text = data.decode("utf-8-sig")
        except UnicodeDecodeError:          # 国内券商导出的 CSV 多为 GBK
            text = data.decode("gb18030", "replace")
        rdr = list(csv.reader(io.StringIO(text)))
        if not rdr: return [], 0
        mapping = {i: norm(h) for i, h in enumerate(rdr[0]) if norm(h)}
        for r in rdr[1:]:
            row = {k: r[i] for i, k in mapping.items() if i < len(r) and str(r[i]).strip()}
            if row.get("code"): rows.append(row)
    out, skipped = [], 0
    for r in rows:
        try:
            out.append({"date": str(r.get("date", ""))[:10], "code": str(r.get("code", "")).zfill(6),
                        "name": str(r.get("name", "") or ""), 
                        "action": "卖出" if "卖" in str(r.get("action", "买入")) else "买入",
                        "price": float(r.get("price")), "qty": int(float(r.get("qty"))),
                        "note": str(r.get("note", "") or "")})
        except (TypeError, ValueError):     # 价格或数量缺失、不是数字
            skipped += 1
    return out, skipped
