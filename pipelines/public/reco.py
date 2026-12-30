# -*- coding: utf-8 -*-
"""行业轮动推荐（三标的）+ 三个月跟踪回溯
池 = 行业 ETF（行业轮动的可交易代理，K 线可回溯）；规则 = 动量复合分（z20×0.5 + z5×0.3 + z1×0.2）
推荐 → 写入跟踪历史（三个月为限，到期归档）；回溯 = 近三个月每月首个交易日按同规则换仓的链式收益 vs 沪深300
"""
import json
from datetime import datetime, timezone, timedelta
import numpy as np

def _load_settings(out_dir):
    try: return json.load(open(out_dir / "reco_settings.json", encoding="utf-8"))
    except Exception: return {"start_date": None, "deleted_tracking": []}

def _save_settings(out_dir, st):
    json.dump(st, open(out_dir / "reco_settings.json", "w", encoding="utf-8"), ensure_ascii=False, indent=1)


CST = timezone(timedelta(hours=8))
NOW = lambda: datetime.now(CST).strftime("%Y-%m-%d %H:%M:%S")
POOL = [("512690","酒ETF"),("512170","医疗ETF"),("512010","医药ETF"),("512800","银行ETF"),
        ("512880","证券ETF"),("515220","煤炭ETF"),("515880","通信ETF"),("512480","半导体ETF"),
        ("588000","科创50ETF"),("159915","创业板ETF"),("510300","沪深300ETF"),("512660","军工ETF"),
        ("512400","有色ETF"),("159928","消费ETF"),("515790","光伏ETF"),("512200","房地产ETF")]
BENCH = "510300"

def to_sym(c):
    c = str(c).zfill(6)
    return ("sh" if c[0] in "569" else "sz") + c

def kline(code, n=250):
    import urllib.request
    sym = to_sym(code)
    # 尝试腾讯
    try:
        url = f"https://web.ifzq.gtimg.cn/appstock/app/fqkline/get?param={sym},day,,,{n},qfq"
        req = urllib.request.Request(url, headers={"Referer": "https://gu.qq.com/", "User-Agent": "Mozilla/5.0"})
        d = json.loads(urllib.request.urlopen(req, timeout=12).read().decode("utf-8", "ignore"))
        rows = d["data"][sym].get("qfqday") or d["data"][sym].get("day") or []
        if rows: return [(r[0], float(r[2])) for r in rows]
    except Exception: pass
    # 兜底新浪
    return _kline_sina(code, n)

def _kline_sina(code, n=250):
    import urllib.request
    sym = to_sym(code)
    url = (f"https://quotes.sina.cn/cn/api/json_v2.php/CN_MarketDataService.getKLineData?"
           f"symbol={sym}&scale=240&ma=no&datalen={min(n,1023)}")
    req = urllib.request.Request(url, headers={"Referer": "https://finance.sina.com.cn/", "User-Agent": "Mozilla/5.0"})
    d = json.loads(urllib.request.urlopen(req, timeout=12).read().decode("utf-8", "ignore"))
    return [(x["day"], float(x["close"])) for x in d]

def score_series(closes):
    """对齐到日期索引的动量复合分（需要 ≥30 根）"""
    import pandas as pd
    s = pd.Series([c for _, c in closes], index=[d for d, _ in closes]).astype(float)
    r20 = s.pct_change(20); r5 = s.pct_change(5); r1 = s.pct_change()
    z = lambda x: (x - x.mean()) / (x.std() if x.std() else 1)
    sc = 0.5 * z(r20) + 0.3 * z(r5) + 0.2 * z(r1)
    return sc.dropna()

def run_reco(out_dir):
    settings = _load_settings(out_dir)
    start_date = settings.get("start_date")
    OUT = out_dir
    hist = {}
    for code, name in POOL:
        try: hist[code] = kline(code)
        except Exception as e: print("kline fail (skip)", code, e)
    bench = hist.get(BENCH) or kline(BENCH)
    global BENCH_SERIES
    BENCH_SERIES = bench
    LEAD = run_leaders(OUT, bench, bench[-1][0], start_date)
    # 当前推荐
    now_sc = {}
    for code, name in POOL:
        if code not in hist: continue
        sc = score_series(hist[code])
        if not sc.empty: now_sc[code] = float(sc.iloc[-1])
    top = sorted(now_sc.items(), key=lambda x: -x[1])[:3]
    name_of = dict(POOL)
    picks = [{"code": c, "name": name_of[c], "score": round(s, 2),
              "price": dict(hist[c])[[d for d, _ in hist[c]][-1]], "date": hist[c][-1][0]} for c, s in top]
    # 跟踪历史（三个月为限）
    try: tracking = json.load(open(OUT / "reco_history.json", encoding="utf-8"))
    except Exception: tracking = []
    today = datetime.now(CST).strftime("%Y-%m-%d")
    tracking = [t for t in tracking if t["date"] != today]
    # ETF 推荐不再写入跟踪表（保留对比回溯）
    # tracking.append(...)
    cutoff = (datetime.now(CST) - timedelta(days=92)).strftime("%Y-%m-%d")
    tracking = [t for t in tracking if t["date"] >= cutoff]
    # 跟踪表：每条推荐 现价 vs 推荐日价格
    last_px = {c: hist[c][-1][1] for c in hist}
    track_rows = []
    for t in tracking:
        for p in t["picks"]:
            px0 = p["price"]; px1 = last_px.get(p["code"])
            track_rows.append({"date": t["date"], "code": p["code"], "name": p["name"],
                               "px0": px0, "px1": px1,
                               "ret": round((px1 / px0 - 1) * 100, 2) if px1 else None, "days_open": None})
    # 三个月规则回放：每月首个交易日换仓，top3 等权，vs 沪深300
    dates = [d for d, _ in bench]
    bench_map = dict(bench)
    months = sorted(set(d[:7] for d in dates))
    rebal = []
    for m in months[-4:-1]:                      # 近三个整月（含当月起点）
        d0 = next((d for d in dates if d[:7] == m), None)
        if d0: rebal.append(d0)
    rebal.append(dates[-1])                       # 期末
    leg = []
    for i in range(len(rebal) - 1):
        d0, d1 = rebal[i], rebal[i + 1]
        if d0 not in bench_map: continue
        scs = {}
        for code, name in POOL:
            if code not in hist: continue
            seg = [x for x in hist[code] if x[0] <= d0]
            if len(seg) < 30: continue
            scs[code] = float(score_series(seg).iloc[-1])
        top3 = sorted(scs.items(), key=lambda x: -x[1])[:3]
        rets = []
        for c, _ in top3:
            m_ = dict(hist[c])
            if d0 in m_ and d1 in m_: rets.append(m_[d1] / m_[d0] - 1)
        bret = bench_map[d1] / bench_map[d0] - 1 if d0 in bench_map and d1 in bench_map else 0
        strat = float(np.mean(rets)) if rets else 0.0
        leg.append({"from": d0, "to": d1,
                    "picks": [dict(POOL2[c])["n"] if False else name_of[c] for c, _ in top3],
                    "strat": round(strat * 100, 2), "bench": round(bret * 100, 2),
                    "excess": round((strat - bret) * 100, 2)})
    cum_s = cum_b = 1.0
    for l in leg:
        cum_s *= (1 + l["strat"] / 100); cum_b *= (1 + l["bench"] / 100)
        l["cum_strat"] = round((cum_s - 1) * 100, 2); l["cum_bench"] = round((cum_b - 1) * 100, 2)
    out = {"meta": {"generated_at": NOW(), "pool": [name_of[c] for c in name_of],
                    "rule": "动量复合分 z(20日)×0.5 + z(5日)×0.3 + z(当日)×0.2 → Top3 等权；每月首个交易日换仓；跟踪三个月为限",
                    "note": "池=行业 ETF（行业轮动的可交易代理）。规则化筛选输出，非投资建议"},
           "current": {"date": today, "picks": picks},
           "tracking": {"rows": track_rows, "since": tracking[0]["date"] if tracking else today, "cap_days": 92},
           "backtest": {"legs": leg},
           "leaders": LEAD, "settings": {"start_date": start_date}}
    json.dump(out, open(OUT / "reco.json", "w", encoding="utf-8"), ensure_ascii=False, indent=1)
    (OUT / "reco.js").write_text("window.__WB_RECO__=" + json.dumps(out, ensure_ascii=False) + ";", encoding="utf-8")
    json.dump(tracking, open(OUT / "reco_history.json", "w", encoding="utf-8"), ensure_ascii=False, indent=1)
    print("reco done:", [p["name"] for p in picks], "| leaders:", [p["name"] for p in LEAD["picks"]])

POOL2 = {}

def _kline_ohlcv_tx(code, n=250):
    import urllib.request
    sym = to_sym(code)
    url = "https://web.ifzq.gtimg.cn/appstock/app/fqkline/get?param=%s,day,,,%d,qfq" % (sym, n)
    req = urllib.request.Request(url, headers={"Referer": "https://gu.qq.com/", "User-Agent": "Mozilla/5.0"})
    d = json.loads(urllib.request.urlopen(req, timeout=12).read().decode("utf-8", "ignore"))
    rows = d["data"][sym].get("qfqday") or d["data"][sym].get("day") or []
    return [(r[0], float(r[1]), float(r[2]), float(r[3]), float(r[4]), float(r[5])) for r in rows]

def _kline_ohlcv_sina(code, n=250):
    import urllib.request
    sym = to_sym(code)
    url = ("https://quotes.sina.cn/cn/api/json_v2.php/CN_MarketDataService.getKLineData?"
           "symbol=%s&scale=240&ma=no&datalen=%d" % (sym, min(n, 1023)))
    req = urllib.request.Request(url, headers={"Referer": "https://finance.sina.com.cn/", "User-Agent": "Mozilla/5.0"})
    d = json.loads(urllib.request.urlopen(req, timeout=12).read().decode("utf-8", "ignore"))
    return [(x["day"], float(x["open"]), float(x["close"]), float(x["high"]), float(x["low"]), float(x["volume"])) for x in d]

KLINE_SRC = ""
def kline_ohlcv(code, n=250):
    """K 线故障转移：腾讯 → 新浪（自动切换）"""
    global KLINE_SRC
    try:
        r = _kline_ohlcv_tx(code, n); KLINE_SRC = "tencent"
        if r: return r
        raise ValueError("空")
    except Exception:
        r = _kline_ohlcv_sina(code, n); KLINE_SRC = "sina"
        return r

import alphas101

LEADERS = {
 "通信设备": [("600487","亨通光电"),("601869","长飞光纤"),("300308","中际旭创")],
 "家电": [("000333","美的集团"),("000651","格力电器")],
 "氟化工": [("603505","金石资源"),("600160","巨化股份")],
 "白酒消费": [("600519","贵州茅台"),("000858","五粮液")],
 "银行": [("601398","工商银行"),("600036","招商银行")],
 "煤炭": [("601088","中国神华"),("601225","陕西煤业")],
 "医药": [("600276","恒瑞医药"),("300760","迈瑞医疗")],
 "证券": [("600030","中信证券")],
 "军工": [("600760","中航沈飞")],
 "光伏": [("601012","隆基绿能")],
 "有色": [("601899","紫金矿业")],
 "房地产": [("001979","招商蛇口"),("600048","保利发展")],
 "半导体": [("002371","北方华创"),("688981","中芯国际")],
 "石油": [("601857","中国石油"),("600938","中国海油")],
 "电力": [("600900","长江电力"),("601985","中国核电")],
}

# 行业标签 → 板块名关键词（同时覆盖东财 BK 与新浪行业口径；缺省用行业标签本身匹配）
ROT_MAP = {
 "通信设备": ["通信"],
 "家电": ["家电", "白色家电"],
 "氟化工": ["氟化工"],
 "白酒消费": ["白酒", "酿酒"],
 "煤炭": ["煤炭"],
 "医药": ["制药", "医药", "医疗", "中药"],
 "证券": ["证券", "券商"],
 "军工": ["航天", "航空装备", "船舶", "军工", "国防"],
 "光伏": ["光伏"],
 "有色": ["金属", "黄金", "有色"],
 "石油": ["石油", "炼化", "油气", "石化", "油田"],
 "电力": ["电力", "公用事业", "电网", "发电"],
}

def atr20(rows):
    trs = []
    for i in range(1, len(rows)):
        h, l, pc = rows[i][3], rows[i][4], rows[i-1][2]
        trs.append(max(h - l, abs(h - pc), abs(l - pc)))
    return float(np.mean(trs[-20:])) if trs else 0.0

def alpha_screen(rows, combo=None):
    """量价原则 + ATR 突破：①收盘突破前一日口径 20 日最高 ②量比20 ≥1.2 ③突破幅度/ATR 计分"""
    closes = [r[2] for r in rows]; highs = [r[3] for r in rows]; vols = [r[5] for r in rows]
    if len(closes) < 25: return None
    c = closes[-1]
    hh20_prev = max(highs[-21:-1])
    vr20 = vols[-1] / float(np.mean(vols[-20:]))
    atr = atr20(rows)
    strength = (c - hh20_prev) / atr if atr > 0 else 0.0
    breakout = c > hh20_prev
    vol_ok = vr20 >= 1.2
    return {"close": c, "hh20_prev": hh20_prev, "vr20": round(vr20, 2), "atr": round(atr, 3),
            "breakout": breakout, "vol_ok": vol_ok, "strength": round(strength, 2),
            "score": round(strength + 0.5 * (vr20 - 1), 2), "passed": breakout and vol_ok}

def _zclamp(v, seq):
    if not seq or v is None: return 0.0
    m = sum(seq) / len(seq); sd = (sum((x - m) ** 2 for x in seq) / len(seq)) ** 0.5
    if sd < 1e-9: return 0.0
    return max(-2.0, min(2.0, (v - m) / sd))

def industry_rotation(OUT):
    """当日板块轮动快照 → LEADERS 各行业的轮动分。
    行业轮动分 z = 0.6×当日板块涨幅 z + 0.4×主力净流入 z（新浪源无净额 → 纯涨幅 z），z 截断 ±2。
    快照缺失/匹配失败返回 None（推荐退化为纯策略分，不阻断）。"""
    try:
        import rotation as _rot
        snap = _rot.get_snapshot(OUT)
    except Exception as e:
        print("rotation snapshot unavailable:", e)
        return None
    boards = snap.get("boards") or []
    rot = {}
    for ind in LEADERS:
        keys = ROT_MAP.get(ind) or [ind]
        hits = [b for b in boards if any(k in (b.get("name") or "") for k in keys)]
        pcts = [b["pct"] for b in hits if b.get("pct") is not None]
        infl = [b["inflow"] for b in hits if b.get("inflow") is not None]
        if not pcts and not infl: continue
        rot[ind] = {"pct": round(sum(pcts) / len(pcts), 2) if pcts else None,
                    "inflow": round(sum(infl) / len(infl), 0) if infl else None}
    if not rot: return None
    pcts = [v["pct"] for v in rot.values() if v["pct"] is not None]
    infl = [v["inflow"] for v in rot.values() if v["inflow"] is not None]
    for v in rot.values():
        zp = _zclamp(v["pct"], pcts) if v["pct"] is not None else 0.0
        zi = _zclamp(v["inflow"], infl) if v["inflow"] is not None else None
        v["z"] = round(zp if zi is None else 0.6 * zp + 0.4 * zi, 3)
    return {"asof": snap.get("asof"), "source": snap.get("source"), "industries": rot}

def run_leaders(OUT, bench, hist_end, start_date=None):
    COMBO = _load_combo(OUT)
    hist = {}
    try:
        futu_amt = {c: {x["date"]: x["amount"] for x in rows}
                    for c, rows in json.load(open(OUT / "futu_klines.json", encoding="utf-8")).items()}
    except Exception:
        futu_amt = {}
    for ind, lst in LEADERS.items():
        for code, name in lst:
            try:
                rows6 = kline_ohlcv(code, 640)      # 最长的因子要约 250 天数据，再加回溯期
                famt = futu_amt.get(code, {})
                rows7 = [(r[0], r[1], r[2], r[3], r[4], r[5], famt.get(r[0]))
                         for r in rows6]
                hist[code] = {"name": name, "industry": ind, "rows": rows7}
            except Exception as e:
                print("leader kline fail", code, e)
    scored, near = [], []
    use_alpha = len(COMBO["alphas"]) > 0
    combo_s, liq = ({}, {})
    if use_alpha:
        panel = alpha_panel(hist)
        combo_s, liq = combo_scores(hist, hist_end, COMBO["alphas"], panel)
    # 读取选中的策略列表（默认=量价原则）
    sel_strats = COMBO.get("strategies", ["量价原则"])
    if not sel_strats: sel_strats = ["量价原则"]
    for code, v in hist.items():
        sc = alpha_screen(v["rows"])
        if sc is None: continue
        # 策略评估：每只股票逐个检测选中的策略
        strat_hits, strat_scores = [], []
        for sn in sel_strats:
            fn = STRAT_FN.get(sn)
            if fn is None: continue
            try:
                ok, sc_val = fn(v["rows"])
                if ok: strat_hits.append(sn); strat_scores.append(float(sc_val) if sc_val else 0.0)
            except Exception: pass
        item = {"code": code, "name": v["name"], "industry": v["industry"], **sc, "date": v["rows"][-1][0],
                "strat_hits": strat_hits, "strat_scores": strat_scores,
                "strat_combo": " + ".join(sel_strats) if sel_strats else "—"}
        if use_alpha and code in combo_s:
            item["combo_score"] = round(combo_s[code], 2)
            item["passed"] = liq.get(code, 0) >= 3e7
            item["score"] = round(combo_s[code], 2)
        elif sel_strats != ["量价原则"] and strat_hits:
            # 自定义策略组合模式：门禁=至少命中 1 个选中策略 + 流动性
            item["passed"] = liq.get(code, 0) >= 3e7
            item["score"] = round(sum(strat_scores) / len(strat_scores), 2) if strat_scores else 0
        elif sel_strats == ["量价原则"]:
            item["passed"] = sc["passed"]
            item["score"] = round(sc["score"], 2)
        else:
            item["passed"] = False
        (scored if item["passed"] else near).append(item)
    # 当日板块轮动 → 排序叠加 tilt（只改排序不改门禁；回放腿为历史区间，不叠轮动）
    ROT = industry_rotation(OUT)
    rot_w = 8.0 if (not use_alpha and sel_strats != ["量价原则"]) else 0.6
    for it in scored + near:
        r = ((ROT or {}).get("industries") or {}).get(it["industry"]) or {}
        it["rot_pct"] = r.get("pct"); it["rot_inflow"] = r.get("inflow"); it["rot_z"] = r.get("z", 0.0)
        it["_sort"] = it["score"] + rot_w * (it.get("rot_z") or 0.0)
    scored.sort(key=lambda x: -x["_sort"]); near.sort(key=lambda x: -x["_sort"])
    picks, used_ind = [], set()
    for it in scored:                       # 每行业限一只，取 3 个不同行业
        if it["industry"] in used_ind: continue
        picks.append(it); used_ind.add(it["industry"])
        if len(picks) == 3: break
    for it in near:                         # 不足 3 只用「接近突破」补位并标注
        if len(picks) == 3: break
        if it["industry"] in used_ind: continue
        it["near"] = True; picks.append(it); used_ind.add(it["industry"])
    settings_l = _load_settings(OUT)
    deleted_l = set(settings_l.get("deleted_tracking", []))
    try: tracking = json.load(open(OUT / "leader_history.json", encoding="utf-8"))
    except Exception: tracking = []
    today = datetime.now(CST).strftime("%Y-%m-%d")
    tracking = [t for t in tracking if t["date"] != today]
    tracking.append({"date": today, "source": "leader_breakout", "picks": [{"code": p["code"], "name": p["name"], "industry": p["industry"],
                                               "price": p["close"]} for p in picks]})
    cutoff = (datetime.now(CST) - timedelta(days=92)).strftime("%Y-%m-%d")
    tracking = [t for t in tracking if t["date"] >= cutoff]
    tracking = [t for t in tracking if t.get("source", "leader_breakout") not in deleted_l]
    last_px = {c: v["rows"][-1][2] for c, v in hist.items()}
    track_rows = []
    for t in tracking:
        for p in t["picks"]:
            px1 = last_px.get(p["code"])
            track_rows.append({"date": t["date"], "code": p["code"], "name": p["name"], "industry": p["industry"],
                               "px0": p["price"], "px1": px1,
                               "ret": round((px1 / p["price"] - 1) * 100, 2) if px1 else None})
    months = sorted(set(r[0][:7] for v in hist.values() for r in v["rows"]))
    rebal = []
    if start_date:
        ms = sorted(set(m for m in months if m >= start_date[:7]))
        rebal = []
        for m in ms[:-1]:
            d0 = min((r[0] for v in hist.values() for r in v["rows"] if r[0][:7] == m), default=None)
            if d0: rebal.append(d0)
        rebal.append(hist_end)
    else:
        rebal = []
        for m in months[-4:-1]:
            d0 = min((r[0] for v in hist.values() for r in v["rows"] if r[0][:7] == m), default=None)
            if d0: rebal.append(d0)
        rebal.append(hist_end)
    legs = []
    for i in range(len(rebal) - 1):
        d0, d1 = rebal[i], rebal[i + 1]
        scs = []
        cb, liq2 = ({}, {})
        if use_alpha: cb, liq2 = combo_scores(hist, d0, COMBO["alphas"], panel)
        for code, v in hist.items():
            seg = [r for r in v["rows"] if r[0] <= d0]
            sc = alpha_screen(seg)
            if sc is None: continue
            hits = []
            for sn in sel_strats:
                fn = STRAT_FN.get(sn)
                if fn is None: continue
                try:
                    ok, sv = fn(seg)
                    if ok: hits.append(sn)
                except Exception: pass
            if use_alpha and code in cb and liq2.get(code, 0) >= 3e7:
                scs.append((code, v["name"], v["industry"], cb[code]))
            elif sel_strats != ["量价原则"] and hits and liq2.get(code, seg[-1][5] * 100 * seg[-1][2]) >= 3e7:
                scs.append((code, v["name"], v["industry"], float(len(hits)) / max(len(sel_strats), 1) * 100))
            elif sc["passed"]:
                scs.append((code, v["name"], v["industry"], sc["score"]))
        scs.sort(key=lambda x: -x[3])
        top, used = [], set()
        for s in scs:                       # 与当日推荐同一规则：每行业限一只
            if s[2] not in used: top.append(s); used.add(s[2])
            if len(top) == 3: break
        rets = []
        for code, _, _, _ in top:
            pre = [r[2] for r in hist[code]["rows"] if r[0] <= d0]
            post = [r[2] for r in hist[code]["rows"] if r[0] <= d1]
            if pre and post: rets.append(post[-1] / pre[-1] - 1)
        strat = float(np.mean(rets)) if rets else 0.0
        bs = [x for x in BENCH_SERIES if x[0] <= d0]; be = [x for x in BENCH_SERIES if x[0] <= d1]
        bret = (be[-1][1] / bs[-1][1] - 1) if (bs and be) else 0.0
        legs.append({"from": d0, "to": d1, "strat_combo": "+".join(COMBO.get("strategies", ["量价原则"])), "picks": [x[1] for x in top],
                     "strat": round(strat * 100, 2), "bench": round(bret * 100, 2),
                     "excess": round((strat - bret) * 100, 2), "cash": len(top) == 0})
    cum_s = cum_b = 1.0
    for l in legs:
        cum_s *= (1 + l["strat"] / 100); cum_b *= (1 + l["bench"] / 100)
        l["cum_strat"] = round((cum_s - 1) * 100, 2); l["cum_bench"] = round((cum_b - 1) * 100, 2)
    return {"pool": {"industries": len(LEADERS), "stocks": sum(len(v) for v in LEADERS.values())},
            "combo": {"builtin": COMBO["builtin"], "alphas": COMBO["alphas"],
                      "computable": alphas101.COMPUTABLE, "active": use_alpha, "strategies": sel_strats, "health": _alpha_health(OUT)},
            "rotation": ({"asof": ROT["asof"], "source": ROT["source"], "weight": rot_w,
                          "rule": "排序分 = 策略分 + weight×行业轮动 z（0.6×当日板块涨幅z + 0.4×主力净流入z）；只改排序不改门禁",
                          "industries": ROT["industries"]} if ROT else {"asof": None, "source": None, "weight": rot_w, "rule": "轮动快照不可用，按纯策略分排序", "industries": {}}),
            "picks": picks, "near": near[:6],
            "tracking": {"rows": track_rows, "since": tracking[0]["date"] if tracking else today, "cap_days": 92},
            "backtest": {"legs": legs}}

BENCH_SERIES = []

# ================= Alpha 组合联动（可实算因子，OHLCV 口径） =================
# 论文信号方向：alpha 值 > 0 → 看多。截面 z-score 后与基础量价分等权合成。

def _zscores(d):
    vals = list(d.values())
    m = sum(vals)/len(vals); sd = (sum((v-m)**2 for v in vals)/len(vals)) ** 0.5
    return {k: ((v-m)/sd if sd else 0.0) for k, v in d.items()}

def alpha_panel(hist):
    """龙头池的因子面板；因子值按编号缓存，回溯各期共用"""
    return alphas101.Panel.from_rows({c: v["rows"] for c, v in hist.items()}, lambda c: hist[c]["industry"])

def combo_scores(hist, d_asof, alpha_ids, panel):
    """组合分 = 量价分与各勾选因子的截面 z 值取平均；因子只取 d_asof 当日的值"""
    base, liq = {}, {}
    for code, v in hist.items():
        seg = [r for r in v["rows"] if r[0] <= d_asof]
        if len(seg) < 30: continue
        sc = alpha_screen(seg)
        if sc: base[code] = sc["score"]
        # 成交额：优先用 Futu 的 amount（元）；没有时用 手 × 100 股 × 收盘价 近似
        liq[code] = seg[-1][6] if len(seg[-1]) > 6 and seg[-1][6] else seg[-1][5] * 100 * seg[-1][2]
    if not base: return {}, {}
    day = max(d for d in panel.dates if d <= d_asof)
    avs = [panel.on(n, day) for n in alpha_ids if n in alphas101.COMPUTABLE]
    zb = _zscores(base)
    zas = [_zscores(d) for d in avs if len(d) >= 5]
    out = {}
    for code in base:
        terms = [zb[code]] + [d[code] for d in zas if code in d]
        out[code] = sum(terms) / len(terms)
    return out, liq

def _alpha_health(OUT):
    """因子可用性分级，由 alpha_health.py 生成；没跑过就返回空"""
    try: return json.load(open(OUT / "alpha_health.json", encoding="utf-8"))["alphas"]
    except Exception: return {}

def _load_combo(OUT):
    try: c = json.load(open(OUT / "alpha_combo.json", encoding="utf-8"))
    except Exception: c = {}
    return {"builtin": c.get("builtin", ["量价原则", "ATR 突破"]), "alphas": [int(x) for x in c.get("alphas", [])], "strategies": c.get("strategies", ["量价原则"])}

# ================= 技术形态策略检测器（六个可勾选策略） =================
STRATEGIES = ["量价原则", "W双底", "头肩底", "箱体突破", "圆弧底", "均线多头+回踩"]

def _strat_量价原则(rows):
    """收盘突破前移 20 日最高 + 量比20 ≥ 1.2（原有逻辑）"""
    c = [r[2] for r in rows]; h = [r[3] for r in rows]; v = [r[5] for r in rows]
    if len(c) < 25: return False, 0
    hh = max(h[-21:-1]); vr = v[-1] / (sum(v[-20:]) / 20)
    ok = c[-1] > hh and vr >= 1.2
    return ok, (c[-1] - hh) / hh * 100 if ok else 0

def _strat_W双底(rows):
    """30 日内两个局部低点价差 ≤3%，现价站上颈线（两低点间反弹高点）"""
    l = [r[4] for r in rows]; c = [r[2] for r in rows]
    if len(l) < 40: return False, 0
    seg = l[-40:]
    # 找两个局部低点
    mids = []
    for i in range(5, len(seg)-5):
        if seg[i] == min(seg[max(0,i-5):i+6]):
            mids.append((i, seg[i]))
    # 去重相邻
    dedup = []
    for i, v in mids:
        if not dedup or i - dedup[-1][0] > 5: dedup.append((i, v))
    if len(dedup) < 2: return False, 0
    lo1 = dedup[-2][1]; lo2 = dedup[-1][1]
    if abs(lo2 - lo1) / max(lo1, 0.01) > 0.03: return False, 0
    # 颈线 = 两低点间最高点
    neck = max(seg[dedup[-2][0]:dedup[-1][0]+1]) if dedup[-1][0] > dedup[-2][0] else 0
    ok = c[-1] > neck and lo2 >= lo1 * 0.97
    return ok, ((c[-1] - neck) / neck * 100) if ok and neck else 0

def _strat_头肩底(rows):
    """60 日内三个局部低点，中间最低（头），两肩相近，现价突破颈线"""
    l = [r[4] for r in rows]; c = [r[2] for r in rows]
    if len(l) < 60: return False, 0
    seg = l[-60:]
    mids = []
    for i in range(8, len(seg)-8):
        if seg[i] == min(seg[max(0,i-8):i+9]):
            mids.append((i, seg[i]))
    dedup = []
    for i, v in mids:
        if not dedup or i - dedup[-1][0] > 8: dedup.append((i, v))
    if len(dedup) < 3: return False, 0
    ls, head, rs = dedup[-3][1], dedup[-2][1], dedup[-1][1]
    ok = head < ls and head < rs and abs(ls - rs) / max(ls, 0.01) < 0.05 and c[-1] > max(ls, rs)
    return ok, ((c[-1] - max(ls, rs)) / max(ls, rs) * 100) if ok else 0

def _strat_箱体突破(rows):
    """20 日振幅 ≤8% 后收盘突破箱体上沿"""
    c = [r[2] for r in rows]; h = [r[3] for r in rows]; l = [r[4] for r in rows]
    if len(c) < 22: return False, 0
    box_h = max(h[-21:-1]); box_l = min(l[-21:-1])
    rng = (box_h - box_l) / box_l if box_l else 1
    ok = rng < 0.08 and c[-1] > box_h
    return ok, ((c[-1] - box_h) / box_h * 100) if ok else 0

def _strat_圆弧底(rows):
    """20 日低价均值前 10 日下降、后 10 日上升（U 型）"""
    l = [r[4] for r in rows]; c = [r[2] for r in rows]
    if len(l) < 22: return False, 0
    ma_l = [sum(l[i-10:i]) / 10 if i >= 10 else l[i] for i in range(len(l))][-20:]
    first_half = ma_l[:10]; second_half = ma_l[10:]
    down = first_half[-1] < first_half[0]
    up = second_half[-1] > second_half[0]
    ok = down and up and c[-1] > ma_l[-1]
    return ok, ((c[-1] - ma_l[0]) / ma_l[0] * 100) if ok else 0

def _strat_均线多头回踩(rows):
    """MA5>MA10>MA20>MA60 多头排列 + 现价回踩至 MA20±2% 内"""
    c = [r[2] for r in rows]
    if len(c) < 60: return False, 0
    ma5 = sum(c[-5:])/5; ma10 = sum(c[-10:])/10
    ma20 = sum(c[-20:])/20; ma60 = sum(c[-60:])/60
    bull = ma5 > ma10 > ma20 > ma60
    pullback = abs(c[-1] - ma20) / ma20 < 0.02 if ma20 else False
    ok = bull and pullback
    return ok, ((c[-1] - ma60) / ma60 * 100) if ok else 0

def _strat_SEPA趋势模板(rows):
    """Minervini SEPA Trend Template（A 股日线参数化近似，来源：Minervini《像冠军一样思考和交易》；
    头条文章 1878164822722564 为其转述）。模板 8 条全过才通过：
    ① 收盘 > MA50 > MA150 > MA200  ② MA200 较 21 个交易日前上行  ③ 收盘 > MA50
    ④ 现价 ≥ 250 日低 ×1.30  ⑤ 现价 ≥ 250 日高 ×0.75（回撤 ≤25%）
    ⑥ RS 相对强度近似：120 日涨幅 >0 且跑赢沪深300 同期 ≥10pp（对应 RS≥70 的"显著跑赢市场"；
       基准不可得时退化为 120 日涨幅 ≥10% 绝对门槛——全市场 RS 分位不可得，登记近似）
    加分（简化 VCP）：近 10 日振幅均值 ≤ 60 日均值 ×0.85 且 近 5 日均量 ≤ 50 日均量（缩量回调收缩）
    score = 120 日涨幅% ×(收缩 ×1.2) + 收缩加分 2。数据不足（<210 根）不通过。
    注：收缩期市场零命中是该策略的正确输出（超强势筛选器），非 bug。"""
    c = [r[2] for r in rows]; h = [r[3] for r in rows]; l = [r[4] for r in rows]; v = [r[5] for r in rows]
    if len(c) < 210: return False, 0
    ma = lambda n: sum(c[-n:]) / n
    ma50, ma150, ma200 = ma(50), ma(150), ma(200)
    ma200_prev = sum(c[-221:-21]) / 200
    if not ma200_prev: return False, 0
    lo250, hi250 = min(l[-250:]), max(h[-250:])
    r120 = c[-1] / c[-121] - 1 if len(c) > 121 else 0.0
    bench_r = None
    try:
        b = BENCH_SERIES
        if b and len(b) > 121:
            b0 = [x for x in b if x[0] <= rows[-121][0]]
            if b0:
                bench_r = b[-1][1] / b0[-1][1] - 1
    except Exception:
        bench_r = None
    rs_ok = (r120 > 0 and bench_r is not None and r120 >= bench_r + 0.10) if bench_r is not None else r120 >= 0.10
    passed = (c[-1] > ma50 > ma150 > ma200 and ma200 > ma200_prev and c[-1] > ma50
              and c[-1] >= lo250 * 1.30 and c[-1] >= hi250 * 0.75 and rs_ok)
    if not passed: return False, 0
    amp = [(h[i] - l[i]) / l[i] for i in range(len(h) - 10, len(h))]
    amp60 = [(h[i] - l[i]) / l[i] for i in range(len(h) - 60, len(h))]
    a10 = sum(amp) / len(amp); a60 = sum(amp60) / len(amp60)
    v5 = sum(v[-5:]) / 5; v50 = sum(v[-50:]) / 50
    vcp = a10 <= a60 * 0.85 and v5 <= v50
    score = r120 * 100 * (1.2 if vcp else 1.0) + (2 if vcp else 0)
    return True, round(score, 2)

STRAT_FN = {
    "量价原则": _strat_量价原则,
    "W双底": _strat_W双底,
    "头肩底": _strat_头肩底,
    "箱体突破": _strat_箱体突破,
    "圆弧底": _strat_圆弧底,
    "均线多头+回踩": _strat_均线多头回踩,
    "SEPA趋势模板": _strat_SEPA趋势模板,
}
