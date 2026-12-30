# -*- coding: utf-8 -*-
"""生成 fixtures/sample 下的演示数据。

全部由固定随机种子生成，不读取任何真实行情、持仓或台账文件：
- 股票名称是“示例…”，代码是 999001 起的假代码；
- 持仓页的指标和告警由 pipelines/public 里的同一套公式算出，数值前后一致；
- 指数、宏观数字只保留大致量级，不对应任何一天的真实数据。

用法：python tools/make_sample_fixtures.py    （需要 numpy）
"""
import json
import sys
from datetime import date, timedelta
from pathlib import Path

import numpy as np

REPO = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(REPO / "pipelines" / "public"))
import alpha_health  # noqa: E402
import ledger as L  # noqa: E402
import positions as P  # noqa: E402

OUT = REPO / "fixtures" / "sample"
RNG = np.random.default_rng(20260105)
DEMO = "演示数据，由脚本随机生成"
STAMP = "2026-01-05 16:00:00"
TODAY = date(2026, 1, 5)
CAPITAL = 100000


def workdays(n, end=TODAY):
    out, d = [], end
    while len(out) < n:
        if d.weekday() < 5:
            out.append(d)
        d -= timedelta(days=1)
    return [x.isoformat() for x in reversed(out)]


DAYS = workdays(260)
ASOF = DAYS[-1]


def u(lo, hi, nd=2):
    return round(float(RNG.uniform(lo, hi)), nd)


def walk(n, start, drift, vol):
    steps = RNG.normal(drift, vol, n)
    return [round(float(x), 2) for x in start * np.exp(np.cumsum(steps))]


def band(x):
    if x < 40:
        return {"label": "收缩", "cls": "dn"}
    return {"label": "中性", "cls": "flat"} if x < 60 else {"label": "扩张", "cls": "up"}


def dump(name, obj):
    (OUT / name).write_text(json.dumps(obj, ensure_ascii=False, indent=1) + "\n", encoding="utf-8")


# ---------------------------------------------------------------- 行业
SECTORS = ["半导体", "软件开发", "通信设备", "消费电子", "电池", "光伏设备", "汽车整车", "汽车零部件", "工程机械",
           "白酒", "食品加工", "家用电器", "化学制药", "医疗器械", "中药", "银行", "证券", "保险", "煤炭开采",
           "石油石化", "有色金属", "贵金属", "钢铁", "化学原料", "电力", "燃气", "水泥建材", "房地产开发",
           "航空机场", "物流", "铁路公路", "航运港口", "游戏", "影视院线", "旅游酒店", "教育", "纺织服装",
           "造纸包装", "农牧饲渔", "环保", "电网设备", "风电设备", "军工电子", "航天航空", "船舶制造", "计算机设备",
           "光学光电子", "塑料制品", "商业零售"]
SECTOR_PCT = {n: round(float(v), 2) for n, v in zip(SECTORS, RNG.normal(0.1, 1.3, len(SECTORS)))}
BY_PCT = sorted(SECTOR_PCT.items(), key=lambda kv: -kv[1])


# ---------------------------------------------------------------- 持仓
STOCKS = [  # 名称, 代码, 风格, 细分, 起始价, 日漂移, 日波动, 行业
    ("示例消费", "999001", "防御", "食品加工", 21.0, 0.0012, 0.011, "食品加工"),
    ("示例电力", "999002", "防御", "水电", 15.0, 0.0001, 0.008, "电力"),
    ("示例芯片", "999003", "成长", "设备", 48.0, -0.0018, 0.022, "半导体"),
]
TRADES = [  # 日期序号（从最近往回数）, 代码, 方向, 数量
    (90, "999001", "买入", 500), (35, "999001", "买入", 300), (70, "999002", "买入", 1200),
    (55, "999003", "买入", 400), (20, "999003", "卖出", 100), (120, "999004", "买入", 600), (80, "999004", "卖出", 600),
]
CLOSED = ("示例物流", "999004", "周期", "快递", 9.0, 0.0008, 0.012, "物流")


def make_positions(latest):
    bars, meta = {}, {}
    for name, code, style, sub, p0, drift, vol, ind in STOCKS + [CLOSED]:
        closes = walk(160, p0, drift, vol)
        vols = [int(v) for v in RNG.lognormal(13, 0.35, 160)]
        bars[code] = list(zip(DAYS[-160:], closes, vols))
        meta[code] = dict(name=name, style=style, style_sub=sub, industry=ind)

    trades = [{"date": bars[c][-back][0], "code": c, "name": meta[c]["name"], "action": act,
               "price": bars[c][-back][1], "qty": qty, "note": DEMO} for back, c, act, qty in TRADES]
    last = {c: b[-1][1] for c, b in bars.items()}
    params = {
        "999001": {"stop_loss": round(last["999001"] * 0.96, 2)},
        "999002": {"stop_loss": round(last["999002"] * 0.90, 2)},
        "999003": {"stop_loss": round(last["999003"] * 0.95, 2), "stop_paused": True, "stop_pause_reason": "演示"},
    }
    for c in params:
        params[c].update(style=meta[c]["style"], style_sub=meta[c]["style_sub"], peers=[])
    dump("ledger.json", {"capital": CAPITAL, "trades": trades, "params": params, "note": DEMO})

    held, realized = L.derive(trades, params)
    rows = []
    for p in held:
        code = p["code"]
        b = bars[code]
        q = {"close": b[-1][1], "pct": round((b[-1][1] / b[-2][1] - 1) * 100, 2)}
        t = P.tech(b)
        P.KLINE_BARS[code] = b
        check = P.analyze(p, q, t, {}, code, CAPITAL)
        pnl = round((q["close"] / p["cost"] - 1) * 100, 2)
        mv = round(q["close"] * p["shares"], 0)
        rows.append({
            "name": p["name"], "code": code, "verdict": check["verdict"], "vtxt": check["vtxt"],
            "style": p["style"], "style_sub": p["style_sub"], "close": q["close"], "pct": q["pct"],
            "cost": p["cost"], "shares": float(p["shares"]), "mv": mv, "pnl_pct": pnl,
            "weight": round(mv / CAPITAL * 100, 2),
            "tech": {k: (round(v, 4) if isinstance(v, float) else v) for k, v in t.items()},
            "check": check, "kdate": b[-1][0],
            "ai_auto": P.auto_summary(q, t, check, pnl), "ai_auto_at": STAMP})
    mv = sum(r["mv"] for r in rows)
    cost = round(sum(p["cost"] * p["shares"] for p in held), 0)
    jq, ld, ref = latest["prosperity"], latest["liquidity"], latest["position_ref"]
    dump("positions.json", {
        "meta": {"generated_at": STAMP, "trade_date": ASOF, "kline_source": DEMO, "trades": len(trades),
                 "realized": realized, "source": DEMO},
        "macro": {
            "jq": jq["index"], "jq_label": jq["band"]["label"], "ld": ld["index"], "ld_label": ld["band"]["label"],
            "asof": ASOF, "policy_asof": STAMP, "reco": ref,
            "lines": [f"流动性 {ld['index']}（{ld['band']['label']}）→ 仓位参考 {ref['band']}",
                      f"景气 {jq['index']}（{jq['band']['label']}）→ 顺周期持仓需要更强的盈利证据"],
            "pol_notes": [DEMO]},
        "portfolio": {"capital": float(CAPITAL), "mv": mv, "cost": cost, "pnl": round(mv - cost, 0),
                      "pnl_pct": round((mv / cost - 1) * 100, 2), "weight": round(mv / CAPITAL * 100, 2),
                      "breach": [f"{r['name']} {r['weight']}% > 20% 单票上限" for r in rows if r["weight"] > 20],
                      "realized": realized},
        "rows": rows})
    return [{"name": r["name"], "code": r["code"], "style": r["style"], "style_sub": r["style_sub"],
             "close": r["close"], "pct": r["pct"], "industry": meta[r["code"]]["industry"],
             "industry_pct": SECTOR_PCT[meta[r["code"]]["industry"]]} for r in rows]


# ---------------------------------------------------------------- 宏观页
def make_policy():
    monthly = [("M1 同比", 4.2, "%"), ("M2 同比", 7.9, "%"), ("制造业 PMI", 50.1, ""), ("PPI 同比", -1.2, "%")]
    ext = [("美元指数", "DINIW", "汇率", 100), ("布伦特原油", "hf_OIL", "商品", 70), ("美铜", "hf_HG", "商品", 5),
           ("黄金", "hf_GC", "商品", 3000), ("日经225", "int_nikkei", "亚太", 40000), ("韩国 EWY", "gb_ewy", "亚太", 80)]
    external = []
    for name, code, kind, base in ext:
        prev, pct = round(base * float(RNG.uniform(0.95, 1.05)), 2), u(-1.5, 1.5)
        external.append({"name": name, "code": code, "kind": kind, "close": round(prev * (1 + pct / 100), 2),
                         "pct": pct, "prev": prev, "ts": STAMP, "date": ASOF})
    themes = [("中国", "制造业 PMI", 50.0, 0.6, ""), ("中国", "M1 同比", 4.0, 0.8, "%"), ("中国", "PPI 同比", -1.2, 0.5, "%"),
              ("中国", "工业增加值同比", 5.5, 0.7, "%"), ("美国", "CPI 同比", 2.7, 0.3, "%"), ("美国", "失业率", 4.2, 0.2, "%"),
              ("美国", "ISM 制造业", 49.5, 1.2, ""), ("美国", "新增非农（万人）", 12.0, 5.0, "")]
    events = []
    for i in range(48):
        region, name, base, sd, unit = themes[i % len(themes)]
        val, prev, fc = (round(base + float(RNG.normal(0, sd)), 1) for _ in range(3))
        diff = round(val - fc, 1)
        surprise = "符合预期" if diff == 0 else ("超预期" if diff > 0 else "低于预期")
        events.append({"date": DAYS[-2 - i * 2], "region": region, "name": name, "value": val, "prev": prev, "forecast": fc,
                       "released": True, "title": f"{region}{name}公布值 {val}{unit}", "detail": DEMO,
                       "level": "red" if i % 3 == 0 else "yellow", "asof": DAYS[-2 - i * 2], "surprise": surprise,
                       "direction": "up" if diff > 0 else ("flat" if diff == 0 else "down")})
    upcoming = []
    for i, (region, name, base, sd, unit) in enumerate(themes[:5]):
        prev = round(base + float(RNG.normal(0, sd)), 1)
        d = (TODAY + timedelta(days=3 + i * 2)).isoformat()
        upcoming.append({"date": d, "region": region, "name": name, "value": None, "prev": prev,
                         "forecast": round(base, 1), "released": False, "title": f"{region}{name}待公布", "detail": DEMO,
                         "level": "yellow", "asof": ASOF, "surprise": None, "direction": "flat"})
    side = [{"name": n, "pct": p, "amount": u(80, 900, 1), "leader": f"示例龙头{i + 1:02d}"} for i, (n, p) in enumerate(BY_PCT)]
    return {
        "asof": STAMP, "source": DEMO, "notes": [DEMO],
        "china_monthly": [{"name": n, "value": f"{v}{x}", "period": "2025-12", "note": DEMO} for n, v, x in monthly],
        "external": external, "events": events, "upcoming": upcoming,
        "industry": {"asof": STAMP, "source": DEMO, "leaders": side[:6], "laggards": side[-6:][::-1],
                     "spread": round(BY_PCT[0][1] - BY_PCT[-1][1], 2), "up": sum(p > 0 for _, p in BY_PCT),
                     "down": sum(p < 0 for _, p in BY_PCT), "holdings": []}}


def factors(spec):
    rows = []
    for name, value, weight, sign in spec:
        rows.append({"name": name, "value": value, "updated": ASOF, "score": u(15, 85, 1), "weight": weight, "direction": sign})
    return rows


def weighted(rows):
    return round(sum(r["score"] * r["weight"] for r in rows), 1)


def make_latest():
    liq = factors([("10Y 国债", "1.85%", 0.2, "逆"), ("US10Y 60 日变化", "+0.12pp", 0.2, "逆"),
                   ("量能比（20/120 日）", "1.06", 0.2, "正"), ("信用脉冲", "+0.8pp", 0.15, "正"),
                   ("两融余额 60 日", "+3.1%", 0.15, "正"), ("M1−M2 剪刀差", "-3.7pp", 0.1, "正")])
    pro = factors([("M1 同比 3 个月变化", "+0.4pp", 0.25, "正"), ("M1 同比", "+4.2%", 0.2, "正"),
                   ("剪刀差 3 个月变化", "+0.6pp", 0.2, "正"), ("信用脉冲", "+0.8pp", 0.35, "正")])
    ld, jq = weighted(liq), weighted(pro)
    ref = {"score": ld, "anchor": round(ld / 10, 1), "band": f"约 {ld / 10:.0f} 成", "yoy_pp": u(-5, 5, 1), "yoy_base": "2025-01-06",
           "date": ASOF, "basis": "流动性指数 ÷ 10", "source": DEMO}

    idx = []
    for code, name, base in [("000001", "上证指数", 3000), ("399001", "深证成指", 10000), ("399006", "创业板指", 2000),
                             ("000688", "科创50", 1000), ("000300", "沪深300", 4000), ("000905", "中证500", 6000),
                             ("000852", "中证1000", 6500)]:
        prev, pct = round(base * float(RNG.uniform(0.97, 1.03)), 2), u(-1.4, 1.4)
        close = round(prev * (1 + pct / 100), 2)
        idx.append({"code": code, "name": name, "close": close, "chg": round(close - prev, 2), "pct": pct,
                    "amt_yi": u(1500, 6000, 0)})
    total = round(idx[0]["amt_yi"] + idx[1]["amt_yi"], 0)
    amt20, amt120 = round(total * 0.95, 0), round(total * 0.90, 0)
    up, down, flat = 2860, 2240, 100
    ups, dns = sum(p > 0 for _, p in BY_PCT), sum(p < 0 for _, p in BY_PCT)
    best, worst = max(idx, key=lambda r: r["pct"]), min(idx, key=lambda r: r["pct"])
    spread = round(best["pct"] - worst["pct"], 2)
    pts = ["成交额高于 20 日均值", "上涨家数多于下跌家数", f"{best['name']}相对较强", "两融余额 60 日小幅上升",
           "外盘涨跌互现", "国债收益率变化不大"]
    lst = idx[0]
    boards = {"up": ups, "down": dns, "total": len(BY_PCT), "divergence": round(BY_PCT[0][1] - BY_PCT[-1][1], 2),
              "strongest": f"{BY_PCT[0][0]} {BY_PCT[0][1]:+.2f}%", "weakest": f"{BY_PCT[-1][0]} {BY_PCT[-1][1]:+.2f}%",
              "list": [{"name": n, "pct": p} for n, p in BY_PCT], "top": [{"name": n, "pct": p} for n, p in BY_PCT[:5]],
              "bottom": [{"name": n, "pct": p} for n, p in BY_PCT[-5:]], "ts": STAMP}
    weather = []
    for name, code, base in [("纳斯达克", ".IXIC", 20000), ("费城半导体", ".SOX", 5000), ("英伟达", "NVDA", 150),
                             ("台积电 ADR", "TSM", 200), ("中概 KWEB", "KWEB", 32), ("道琼斯", ".DJI", 42000),
                             ("恒生指数", "HSI", 22000), ("日经225", "N225", 40000), ("韩国 EWY", "EWY", 80)]:
        pct = u(-2, 2)
        weather.append({"name": name, "code": code, "close": round(base * float(RNG.uniform(0.95, 1.05)), 2), "pct": pct,
                        "date": ASOF, "trans": u(0.03, 0.22, 3) if len(weather) < 6 else None})
    return {
        "meta": {"generated_at": STAMP, "mode": "demo", "trade_date": ASOF, "framework_note": DEMO, "ingest_ts": STAMP,
                 "quotes_ts": STAMP, "notes": [DEMO]},
        "weather": {"items": weather, "summary": f"{sum(w['pct'] > 0 for w in weather)} 涨 {sum(w['pct'] < 0 for w in weather)} 跌（演示数据）"},
        "ashare": {
            "indices": idx, "amt_total_yi": total, "liangbi20": round(total / amt20, 2),
            "analysis": {
                "asof": ASOF, "basis": DEMO,
                "price": {"last": lst["close"], "chg_1d": lst["pct"], "chg_5d": u(-3, 3), "chg_20d": u(-5, 5),
                          "chg_yoy": u(-10, 15), "pos20_pct": u(20, 80, 1), "pos60_pct": u(20, 80, 1), "asof": ASOF},
                "volume": {"amt_now_yi": total, "amt20_yi": amt20, "amt120_yi": amt120, "vs20": round(total / amt20, 2),
                           "liangbi": round(amt20 / amt120, 2)},
                "breadth": {"up": up, "down": down, "up_pct": round(up / (up + down + flat) * 100, 1), "ratio": round(up / down, 2),
                            "zt": 52, "dt": 9, "degraded": False, "source": DEMO},
                "structure": {"strongest": f"{best['name']} {best['pct']:+.2f}%", "weakest": f"{worst['name']} {worst['pct']:+.2f}%", "divergence": spread,
                              "up": sum(r["pct"] > 0 for r in idx), "down": sum(r["pct"] < 0 for r in idx)},
                "forecast": {"label": "中性偏多", "net_votes": 1, "votes": 5, "method": "规则投票（演示）", "points": pts[:3], "points_all": pts}}},
        "liquidity": {
            "index": ld, "asof": ASOF, "band": band(ld), "factors": liq,
            "daily": {"asof": ASOF, "amt20_yi": amt20, "amt120_yi": amt120, "liangbi": round(amt20 / amt120, 2),
                      "margin_ts": DAYS[-2], "margin_gap_days": 1, "cn10y_ts": ASOF, "note": DEMO},
            "status_rows": [{"k": k, "v": v} for k, v in [("数据日期", ASOF), ("两融", DAYS[-2]), ("国债收益率", ASOF),
                                                           ("成交额", ASOF), ("说明", DEMO)]]},
        "prosperity": {
            "index": jq, "band": band(jq), "factors": pro, "daily": {"asof": ASOF, "m1_ts": "2025-12", "m1_gap_days": 5, "note": DEMO},
            "context_rows": [{"name": n, "value": v, "period": "2025-12", "note": DEMO} for n, v in
                             [("制造业 PMI", "50.1"), ("PPI 同比", "-1.2%"), ("工业增加值同比", "+5.6%"), ("社融存量同比", "+8.2%")]]},
        "position_ref": ref,
        "sources": [{"name": n, "status": "ok", "ts": STAMP, "note": DEMO, "fallback": "", "fallback_tried": False,
                     "fallback_ok": False, "fallback_result": ""} for n in
                    ["A股指数", "全球指数", "涨跌家数", "行业板块", "货币供应", "社会融资", "国债收益率", "两融余额", "成交额", "外部指标"]],
        "breadth": {"up": up, "down": down, "flat": flat, "total": up + down + flat, "ratio": round(up / down, 2),
                    "up_pct": round(up / (up + down + flat) * 100, 1), "zt": 52, "dt": 9, "up5": 148, "dn5": 61, "pages": 52,
                    "ts": STAMP, "boards": boards}}


def make_series():
    days = DAYS[-200:]

    def smooth(level, sd):
        x, out = level, []
        for e in RNG.normal(0, sd, len(days)):
            x = float(np.clip(x + 0.04 * (level - x) + e, 3, 97))
            out.append(round(x, 1))
        return out

    return {"meta": {"generated_at": STAMP, "note": DEMO},
            "景气": {"dates": days, "v": smooth(48, 2.0)}, "流动性": {"dates": days, "v": smooth(55, 2.4)},
            "scores": {k: {"dates": days, "v": smooth(50, 3.0)} for k in ["M1同比", "信用脉冲", "两融60", "量能比", "cn10y"]}}


# ---------------------------------------------------------------- 推荐页
BUILTIN = ["量价原则", "ATR 突破"]
STRATEGIES = ["W双底", "量价原则"]


def make_reco():
    etfs = [(f"9991{i:02d}", f"示例ETF{i:02d}") for i in range(1, 17)]
    leaders = [(f"9992{i:02d}", f"示例龙头{i:02d}", SECTORS[i * 3]) for i in range(1, 11)]
    month_ends = [d for d, n in zip(DAYS, DAYS[1:]) if d[:7] != n[:7]] + [ASOF]

    def etf_pick(c, n):
        return {"code": c, "name": n, "score": u(1, 9), "price": u(0.8, 3.0, 3), "date": ASOF}

    def chain(legs):
        cs = cb = 1.0
        for g in legs:
            cs, cb = cs * (1 + g["strat"] / 100), cb * (1 + g["bench"] / 100)
            g["cum_strat"], g["cum_bench"] = round((cs - 1) * 100, 2), round((cb - 1) * 100, 2)
        return legs

    def leg(a, b, pool, **extra):
        picks = [pool[int(i)] for i in RNG.choice(len(pool), 3, replace=False)]
        rets = [u(-7, 8) for _ in picks]
        strat, bench = round(sum(rets) / 3, 2), BENCH[(a, b)]
        return {"from": a, "to": b, "picks": [p[1] for p in picks],
                "strat": strat, "bench": bench, "excess": round(strat - bench, 2), **extra}

    spans = list(zip(month_ends[-4:-1], month_ends[-3:]))
    BENCH = {s: u(-4, 4) for s in spans}
    combo_text = " + ".join(STRATEGIES)
    range_id, label = "demo-1", f"{spans[0][0]} ~ {spans[-1][1]}"
    leader_legs = chain([leg(a, b, leaders, strat_combo=combo_text, cash=False, range_id=range_id, range_label=label) for a, b in spans])
    health = json.loads((OUT / "alpha_health.json").read_text(encoding="utf-8"))["alphas"]
    ranges = [{"id": range_id, "label": label, "strategies": STRATEGIES, "alphas": [], "start": spans[0][0], "end": spans[-1][1],
               "win": [spans[0][0], spans[-1][1]], "combo_desc": combo_text, "legs": leader_legs,
               "cum_strat": leader_legs[-1]["cum_strat"], "cum_bench": leader_legs[-1]["cum_bench"]}]

    def leader_row(c, n, ind, near):
        close, atr, rz = u(12, 90), u(0.3, 2.5), u(-1.5, 2.0)
        score = u(1.0, 4.0) if near else u(4.0, 8.0)
        hh = round(close * (1.02 if near else 0.98), 2)
        return {"code": c, "name": n, "industry": ind, "close": close, "hh20_prev": hh, "vr20": u(0.7, 1.1) if near else u(1.3, 2.4),
                "atr": atr, "breakout": not near, "vol_ok": not near, "strength": u(-1, 3), "score": score, "passed": not near,
                "date": ASOF, "strat_hits": STRATEGIES[: 0 if near else 2], "strat_scores": [u(1, 6) for _ in STRATEGIES[: 0 if near else 2]],
                "strat_combo": combo_text, "rot_pct": SECTOR_PCT[ind], "rot_inflow": u(-20, 30), "rot_z": rz,
                "_sort": round(score + 8 * rz, 2), "near": near}

    entry = DAYS[-15]
    tracked = []
    for c, n, ind in leaders[:3]:
        p0 = u(12, 90)
        p1 = round(p0 * float(RNG.uniform(0.95, 1.07)), 2)
        tracked.append({"date": entry, "code": c, "name": n, "industry": ind, "px0": p0, "px1": p1, "ret": round((p1 / p0 - 1) * 100, 2)})
    dump("leader_history.json", [{"date": entry, "source": DEMO, "picks": [
        {"code": t["code"], "name": t["name"], "industry": t["industry"], "price": t["px0"]} for t in tracked]}])
    settings = {"start_date": spans[0][0], "replay_ranges": [{"id": range_id, "start": spans[0][0], "end": spans[-1][1],
                "strategies": STRATEGIES, "alphas": [], "label": label}], "deleted_legs": []}
    dump("reco_settings.json", {"replay_ranges": settings["replay_ranges"], "deleted_legs": []})
    combo = {"builtin": BUILTIN, "alphas": [], "strategies": STRATEGIES}
    dump("alpha_combo.json", combo)
    return {
        "meta": {"generated_at": STAMP, "pool": [n for _, n in etfs], "rule": "20 日动量排名前三（演示）", "note": DEMO},
        "current": {"date": ASOF, "picks": [etf_pick(c, n) for c, n in etfs[:3]]},
        "tracking": {"rows": [], "since": spans[0][0], "cap_days": 92},
        "backtest": {"legs": chain([leg(a, b, etfs) for a, b in spans])},
        "leaders": {
            "pool": {"industries": len({x[2] for x in leaders}), "stocks": len(leaders)},
            "combo": {**combo, "computable": [n for n in range(1, 102) if n != 56], "active": False, "health": health},
            "rotation": {"asof": STAMP, "source": DEMO, "weight": 8.0, "rule": "排序分 = 策略分 + 8 × 行业标准分；只改排序，不改门槛",
                         "industries": {x[2]: {"pct": SECTOR_PCT[x[2]], "inflow": u(-20, 30), "z": u(-1.5, 2.0)} for x in leaders}},
            "picks": [leader_row(*x, near=False) for x in leaders[:3]], "near": [leader_row(*x, near=True) for x in leaders[3:9]],
            "tracking": {"rows": tracked, "since": entry, "cap_days": 92},
            "backtest": {"legs": leader_legs, "ranges": ranges}},
        "settings": settings}


def main():
    OUT.mkdir(parents=True, exist_ok=True)
    policy, latest = make_policy(), make_latest()
    policy["industry"]["holdings"] = make_positions(latest)
    latest["policy"] = policy
    dump("policy.json", policy)
    dump("latest.json", latest)
    dump("series.json", make_series())
    alpha_health.write(OUT / "alpha_health.json", STAMP)
    dump("reco.json", make_reco())
    print("已生成：", ", ".join(sorted(p.name for p in OUT.glob("*.json"))))


if __name__ == "__main__":
    main()
