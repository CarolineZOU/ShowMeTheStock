# -*- coding: utf-8 -*-
"""持仓复盘引擎
输入：<输出目录>/ledger.json（逐笔成交台账，由服务端同步）
输出：<输出目录>/positions.json + positions.js
规则：必过门槛 3 项 / 离场信号(破MA60+MACD死叉) / 止损 3–5% 纪律带 / 同链背离 / 量价 / 组合门禁 60%·20%
纪律：全部为规则化告警与算术参考位，不构成交易指令，也不会下单
"""
import json, urllib.request
from datetime import datetime, timezone, timedelta
import numpy as np

CST = timezone(timedelta(hours=8))
OUT = None  # set by init
NOW = lambda: datetime.now(CST).strftime("%Y-%m-%d %H:%M:%S")

def init(out_dir):
    global OUT
    OUT = out_dir

def _http(url, referer="https://finance.sina.com.cn/", timeout=10):
    req = urllib.request.Request(url, headers={"Referer": referer, "User-Agent": "Mozilla/5.0"})
    return urllib.request.urlopen(req, timeout=timeout)

def to_sym(code):
    c = str(code).zfill(6)
    return ("sh" if c[0] in "569" else "sz") + c

def fetch_quotes(codes):
    """sina s_ 批量 → {code6: {close, pct, amt_yi}}"""
    out = {}
    if not codes: return out
    try:
        txt = _http("https://hq.sinajs.cn/list=" + ",".join("s_" + to_sym(c) for c in codes)).read().decode("gbk", "ignore")
        for line in txt.strip().splitlines():
            if '="' not in line: continue
            sym = line.split("hq_str_s_")[1].split("=")[0]
            p = line.split('="')[1].rstrip('";').split(",")
            if len(p) < 6: continue
            out[sym[2:]] = {"close": float(p[1]), "pct": float(p[3]), "amt_yi": float(p[5]) / 1e4}
    except Exception as e:
        print("quotes fail:", e)
    return out

def _kline_tencent(code, n=160):
    sym = to_sym(code)
    url = f"https://web.ifzq.gtimg.cn/appstock/app/fqkline/get?param={sym},day,,,{n},qfq"
    d = json.loads(_http(url, referer="https://gu.qq.com/", timeout=12).read().decode("utf-8", "ignore"))
    node = d["data"][sym]
    rows = node.get("qfqday") or node.get("day") or []
    return [(r[0], float(r[2]), float(r[5])) for r in rows]

def _kline_sina(code, n=160):
    sym = to_sym(code)
    url = (f"https://quotes.sina.cn/cn/api/json_v2.php/CN_MarketDataService.getKLineData?"
           f"symbol={sym}&scale=240&ma=no&datalen={min(n, 1023)}")
    d = json.loads(_http(url, referer="https://finance.sina.com.cn/", timeout=12).read().decode("utf-8", "ignore"))
    return [(x["day"], float(x["close"]), float(x["volume"])) for x in d]

KLINE_SRC = ""
def fetch_kline(code, n=160):
    """K 线故障转移：腾讯 ifzq → 新浪（自动切换，来源记录进 meta）"""
    global KLINE_SRC
    try:
        r = _kline_tencent(code, n); KLINE_SRC = "tencent"
        if r: return r
        raise ValueError("空")
    except Exception:
        r = _kline_sina(code, n); KLINE_SRC = "sina"
        return r

def ema(vals, n):
    a = 2 / (n + 1); out = [vals[0]]
    for v in vals[1:]: out.append(out[-1] * (1 - a) + v * a)
    return out

def tech(bars):
    closes = [b[1] for b in bars]; vols = [b[2] for b in bars]
    c = closes[-1]
    ma = lambda n: float(np.mean(closes[-n:])) if len(closes) >= n else None
    ma5, ma10, ma20, ma60 = ma(5), ma(10), ma(20), ma(60)
    ma60_prev = float(np.mean(closes[-61:-1])) if len(closes) >= 61 else None
    slope = None if (ma60 is None or not ma60_prev) else (ma60 / ma60_prev - 1) * 100
    lo20, hi20 = min(closes[-20:]), max(closes[-20:])
    lo60, hi60 = min(closes[-60:]), max(closes[-60:])
    pos = lambda lo, hi: 50.0 if hi == lo else (c - lo) / (hi - lo) * 100
    e12, e26 = ema(closes, 12), ema(closes, 26)
    dif = [a - b for a, b in zip(e12, e26)]
    dea = ema(dif, 9)
    hist = 2 * (dif[-1] - dea[-1]); hist_prev = 2 * (dif[-2] - dea[-2]) if len(dif) > 1 else None
    def rsi(n):
        deltas = np.diff(np.array(closes, dtype=float))
        if len(deltas) < n + 1: return None
        gains = np.where(deltas > 0, deltas, 0.0); losses = np.where(deltas < 0, -deltas, 0.0)
        ag, al = float(gains[:n].mean()), float(losses[:n].mean())
        for i in range(n, len(deltas)):
            ag = (ag * (n - 1) + gains[i]) / n; al = (al * (n - 1) + losses[i]) / n
        return 100.0 if al == 0 else 100 * ag / (ag + al)
    vr20 = vols[-1] / float(np.mean(vols[-20:])) if len(vols) >= 20 else None
    return {"ma5": ma5, "ma10": ma10, "ma20": ma20, "ma60": ma60, "ma60_slope": slope,
            "pos20": round(pos(lo20, hi20), 1), "pos60": round(pos(lo60, hi60), 1),
            "dif": dif[-1], "dea": dea[-1], "hist": hist, "hist_prev": hist_prev,
            "rsi6": round(rsi(6), 1), "rsi14": round(rsi(14), 1), "vr20": round(vr20, 2) if vr20 else None,
            "lo20": lo20, "hi20": hi20, "lo60": lo60, "hi60": hi60, "closes5": closes[-5:],
            "closes20": closes[-20:], "dates20": [b[0] for b in bars[-20:]]}

def _exit_days(bars):
    """连续满足『收于MA60下方且MACD死叉状态』的交易日数（近端往回数，遇断即止）"""
    closes = [b[1] for b in bars]
    if len(closes) < 61: return 0
    n = 0
    for i in range(len(closes) - 1, 59, -1):
        seg = closes[:i + 1]
        m60 = float(np.mean(seg[-60:]))
        e12, e26 = ema(seg, 12), ema(seg, 26)
        dead = (e12[-1] - e26[-1]) < ema([a - b for a, b in zip(e12, e26)], 9)[-1]
        if seg[-1] < m60 and dead: n += 1
        else: break
    return n

def analyze(pos, quote, t, peers_pct, code, capital=100000):
    c = quote["close"]; T = t
    gates = [
        ("① 价 > MA60", c > T["ma60"], f"现价 {c:.2f} vs MA60 {T['ma60']:.2f} ({(c/T['ma60']-1)*100:+.1f}%)"),
        ("② MA60 斜率 > 0", (T["ma60_slope"] or 0) > 0, f"{T['ma60_slope']:+.3f}%/日"),
        ("③ 短均线多头 MA5>MA10>MA20", (T["ma5"] > T["ma10"] > T["ma20"]), f"MA5 {T['ma5']:.2f} / MA10 {T['ma10']:.2f} / MA20 {T['ma20']:.2f}"),
    ]
    exit_sig = (c < T["ma60"]) and (T["dif"] < T["dea"]) and (T["hist"] is not None and T["hist"] < 0)
    exit_days = _exit_days(KLINE_BARS.get(code, []))
    # 止损
    stop = float(pos.get("stop_loss") or 0)
    paused = bool(pos.get("stop_paused"))
    if paused: stop_note, stop_cls = f"止损暂停（{pos.get('stop_pause_reason','手动设置')}）—— 引擎只提示不催办", "warn"
    elif stop <= 0: stop_note, stop_cls = "🔴 止损字段为 0 = 无保护敞口，最高优先级待决", "bad"
    else:
        dist = (stop / c - 1) * 100
        if dist < -5: stop_note, stop_cls = f"🔴 止损 {stop:.2f} 已脱锚（距现价 {dist:+.1f}%，>5%）→ 算术参考上移 {c*0.95:.2f}（−5%，非新设指令）", "bad"
        elif dist <= -3: stop_note, stop_cls = f"🟢 止损 {stop:.2f} 有效（距现价 {dist:+.1f}%，3–5% 纪律带内）", "ok"
        else: stop_note, stop_cls = f"🟡 止损 {stop:.2f} 距现价 {dist:+.1f}%，低于 3% 带宽下沿——注意日内波动直接触发", "warn"
    # 板块/同链背离
    div = None; div_txt = None
    if peers_pct:
        base = float(np.mean(list(peers_pct.values())))
        div = quote["pct"] - base
        names = ",".join(peers_pct.keys())
        div_txt = f"个股 {quote['pct']:+.2f}% vs 同链均值 {base:+.2f}%（{names}）→ {div:+.2f}pp" + ("，🚨 主动弱势" if div < -2 else ("，主动强势" if div > 2 else "，基本同步"))
    # 量价
    vr = T["vr20"]
    vol_txt = ("— " if vr is None else (f"量比20 {vr:.2f}×（放量）" if vr > 1.2 else (f"量比20 {vr:.2f}×（缩量）" if vr < 0.8 else f"量比20 {vr:.2f}×（常量）")))
    # 建议
    advice = []
    ngate = sum(1 for _, ok, _ in gates if ok)
    if exit_sig: advice.append(f"🔴 离场信号成立（有效跌破 MA60 + MACD 死叉，已持续 {exit_days} 个交易日）→ 框架默认处置 = 减半仓（引擎仅告警，不代执行）")
    if stop_cls == "bad" and not paused: advice.append(stop_note)
    if ngate < 3: advice.append(f"必过门槛 {ngate}/3 通过 → " + ("全部否决 = 禁止加仓（框架 A 类禁出区间）" if ngate == 0 else "部分通过 = 观察仓，不加仓"))
    else: advice.append("必过门槛 3/3 通过 ✅ → 顺势持有区间")
    if T["pos20"] == 0: advice.append(f"20 日收盘新低（pos20=0.0%，20 日低 {T['lo20']:.2f}）——左侧信号，禁补仓")
    if T["rsi6"] < 20: advice.append(f"RSI6 {T['rsi6']} 深度超卖——超卖是状态不是买入授权")
    if vr is not None and vr > 1.2 and quote["pct"] < 0: advice.append(vol_txt + " + 收跌 = 放量下跌，承接盘弱")
    if div is not None and div < -2: advice.append("同链" + div_txt.split("→")[-1].strip() + " → 与板块 β 可分离，属个股 α 问题，重点核对个体事件")
    advice.append(stop_note if stop_cls != "bad" or paused else "")
    advice = [a for a in advice if a]
    # 操盘计划（trade-plan 结构：观察线 / 纪律止损带 / 目标参考 / 风险预算手数 / 检查清单）
    stop_ref = round(c * 0.95, 2)
    watch_line = round(min(T["lo20"], T["ma20"]), 2)
    target1 = round(T["ma20"], 2) if c < T["ma20"] else round(T["hi20"], 2)
    risk_budget = 0.01 * capital
    risk_qty = int(risk_budget / max(c - stop_ref, 0.01))
    plan = {"watch_line": watch_line, "stop_ref": stop_ref,
            "stop_discipline": "−5% 纪律带（算术参考，非新设指令）",
            "target1": target1, "target_note": ("MA20 = 第一压力/回补参考" if c < T["ma20"] else "20日高 = 第一目标参考"),
            "risk_budget": round(risk_budget, 0), "risk_qty": risk_qty,
            "risk_note": f"单笔风险预算 1%×capital = {risk_budget:.0f} 元 → 止损带宽度 {c-stop_ref:.2f} 元 → 理论手数 ≈ {risk_qty} 股（仅结构参考，实际仓位服从框架锚）",
            "checklist": [g[0] + ("✅" if g[1] else "❌") for g in gates] + ["离场信号" + ("触发🔴" if exit_sig else "未触发")]}
    verdict = "🔴" if ((stop_cls == "bad" and not paused) or exit_sig or (T["pos20"] == 0 and (vr or 0) > 1.2)) else ("🟡" if ngate < 3 or c < T["ma20"] else "🟢")
    vtxt = {"🔴": "风控触发——见下方建议", "🟡": "观察仓——不加仓、跟观察线", "🟢": "正常持有——按止损纪律执行"}[verdict]
    return {"gates": gates, "exit_sig": exit_sig, "stop_note": stop_note, "stop_cls": stop_cls,
            "div_txt": div_txt, "vol_txt": vol_txt, "verdict": verdict, "vtxt": vtxt, "advice": advice, "plan": plan}

def auto_summary(quote, t, check, pnl_pct):
    """把规则结果拼成一句话，供页面展示（纯规则，不调用模型）"""
    parts = []
    if pnl_pct is not None: parts.append(f"{'浮盈' if pnl_pct >= 0 else '浮亏'} {pnl_pct:+.2f}%")
    parts.append(f"20 日区间位置 {t['pos20']:.1f}%（{t['lo20']:.2f} ~ {t['hi20']:.2f}）")
    parts.append("位于 MA20 " + ("上方" if quote["close"] >= t["ma20"] else "下方"))
    parts.append("MACD " + ("金叉" if t["dif"] >= t["dea"] else "死叉"))
    parts.append(f"RSI6 {t['rsi6']:.1f}")
    parts.append(f"必过门槛 {sum(1 for g in check['gates'] if g[1])}/3")
    return " · ".join(parts)

def reco_ref(ref):
    """latest.json 的仓位参考；没有数值时返回 None，页面显示「—」"""
    return ref if isinstance(ref.get("anchor"), (int, float)) else None

KLINE_BARS = {}

def run_positions():
    import ledger as L
    lg = json.load(open(OUT / "ledger.json", encoding="utf-8"))
    poss, realized = L.derive(lg.get("trades", []), lg.get("params", {}))
    capital = float(lg.get("capital", 100000))
    codes = [str(p["code"]) for p in poss]
    peer_codes = [str(x) for p in poss for x in (p.get("peers") or [])]
    quotes = fetch_quotes(sorted(set(codes + peer_codes)))
    rows, used = [], []
    for p in poss:
        code = str(p["code"])
        q = quotes.get(code)
        if not q:
            rows.append({"name": p.get("name"), "code": code, "verdict": "⚪", "vtxt": "行情未取得",
                         "advice": ["新浪行情未返回，请重试刷新"]}); continue
        try: bars = fetch_kline(code)
        except Exception as e:
            rows.append({"name": p.get("name"), "code": code, "verdict": "⚪", "vtxt": "K线未取得",
                         "advice": [f"腾讯 ifzq 未返回（{e}）"]}); continue
        KLINE_BARS[code] = bars
        T = tech(bars)
        peers = [str(x) for x in (p.get("peers") or [])]
        peers_pct = {pc: quotes[pc]["pct"] for pc in peers if pc in quotes}
        a = analyze(p, q, T, peers_pct, code, capital)
        cost, shares = float(p.get("cost") or 0), float(p.get("shares") or 0)
        mv = q["close"] * shares
        pnl_pct = round((q["close"] / cost - 1) * 100, 2) if cost else None
        rows.append({"name": p.get("name"), "code": code, "verdict": a["verdict"], "vtxt": a["vtxt"],
                     "style": p.get("style"), "style_sub": p.get("style_sub"),
                     "close": q["close"], "pct": q["pct"], "cost": cost, "shares": shares,
                     "mv": round(mv, 0), "pnl_pct": pnl_pct,
                     "weight": None, "tech": T, "check": a, "kdate": bars[-1][0],
                     "ai_auto": auto_summary(q, T, a, pnl_pct), "ai_auto_at": NOW()})
        used.append(code)
    total_mv = sum(r["mv"] for r in rows if r.get("mv"))
    for r in rows:
        if r.get("mv") is not None: r["weight"] = round(r["mv"] / capital * 100, 2)   # 占总资产（门禁分母）
    cost_sum = sum(float(p.get("cost") or 0) * float(p.get("shares") or 0) for p in poss)
    breach = [f"{r['name']} {r['weight']}% > 20% 单票上限" for r in rows if (r.get("weight") or 0) > 20]
    # 宏观联动
    macro = {"lines": []}
    try:
        latest = json.load(open(OUT / "latest.json", encoding="utf-8"))
        jq, ld = latest["prosperity"], latest["liquidity"]
        macro = {"jq": jq["index"], "jq_label": jq["band"]["label"], "ld": ld["index"], "ld_label": ld["band"]["label"],
                 "asof": latest["meta"]["trade_date"],
                 "reco": reco_ref(latest["position_ref"]),
                 "lines": [f"流动性 {ld['index']}（{ld['band']['label']}）→ 仓位参考{latest['position_ref']['band']}：收缩/中低档 = 禁加仓、优先防御",
                           f"景气 {jq['index']}（{jq['band']['label']}）→ 成长/周期持仓的盈利兑现证据要求提高；防御持仓受实际利率与避险流驱动"]}
    except Exception as e:
        macro["lines"] = [f"宏观联动读取失败（{e}）——请先在宏观页完成一次数据录入"]
    out = {"meta": {"generated_at": NOW(), "trade_date": max((r.get("kdate") or "") for r in rows) if rows else "",
                    "kline_source": KLINE_SRC,
                    "trades": len(lg.get("trades", [])), "realized": realized,
                    "source": "操盘台账（逐笔成交，手工录入）｜行情=新浪 s_｜K线=腾讯 ifzq 前复权"},
           "macro": macro,
           "portfolio": {"capital": capital, "mv": round(total_mv, 0), "cost": round(cost_sum, 0),
                         "pnl": round(total_mv - cost_sum, 0),
                         "pnl_pct": round((total_mv / cost_sum - 1) * 100, 2) if cost_sum else None,
                         "weight": round(total_mv / capital * 100, 2), "breach": breach, "realized": realized},
           "rows": rows}
    json.dump(out, open(OUT / "positions.json", "w", encoding="utf-8"), ensure_ascii=False, indent=1)
    (OUT / "positions.js").write_text("window.__WB_POSITIONS__=" + json.dumps(out, ensure_ascii=False) + ";", encoding="utf-8")
    print("positions done:", len(rows), "只")
