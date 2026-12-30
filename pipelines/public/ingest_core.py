# -*- coding: utf-8 -*-
"""宏观数据管线
模式：ingest 全量录入（宏观月度+日频因子+两大指数回放+行情） / quotes 只刷行情节点
输出：<输出目录>/latest.json 和 series.json
规则：滚动5年分位打分；月频按发布时滞对齐；日频 T+1。指数权重：
     景气:  M1_d3 .25 + M1同比 .20 + M1M2_d3 .20 + 信用脉冲 .35
     流动性: cn10y水平(逆) .20 + us10y_d60(逆) .20 + 量能比 .20 + 信用脉冲 .15 + 两融60 .15 + M1M2_d3 .10
数据源（全部本机直取）：akshare（货币/社融/贷款/PMI/PPI/工业/两融/中美国债/美股/港股）+ 新浪实时 + 东财历史K线
"""
import json, re, argparse
from datetime import datetime, timezone, timedelta
from pathlib import Path
import numpy as np
import pandas as pd

CST = timezone(timedelta(hours=8))
NOW = lambda: datetime.now(CST).strftime("%Y-%m-%d %H:%M:%S")
from paths import OUT
CACHE = OUT / "cache"
OUT.mkdir(parents=True, exist_ok=True)
CACHE.mkdir(parents=True, exist_ok=True)


def _cached(name, ttl_days, fetch_fn):
    """带 TTL 的 CSV 缓存：宏观月度/两融/国债/指数日K。
    拉取失败时回退过期缓存（本机网络对东财偶发断连，过期数据优于崩溃）"""
    f = CACHE / name
    try:
        if f.exists() and (datetime.now() - datetime.fromtimestamp(f.stat().st_mtime)).days < ttl_days:
            return pd.read_csv(f)
    except Exception as e:
        print("cache read fail", name, e)
    try:
        df = fetch_fn()
    except Exception as e:
        if f.exists():
            print("fetch fail, fallback to STALE cache", name, ":", str(e)[:120])
            return pd.read_csv(f)
        raise
    df.to_csv(f, index=False)
    return df


def _month_series(df, value_col, lag, date_pat=r"(\d{4})年(\d{1,2})月", date_col=None):
    """月度报表 → 以『可用日』(月末+发布时滞) 为索引的序列"""
    if date_col:
        parts = df[date_col].astype(str).str.extract(r"(\d{4})(\d{2})")
    else:
        parts = df["月份"].astype(str).str.extract(date_pat)
    avail = pd.to_datetime(dict(year=parts[0].astype(float), month=parts[1].astype(float), day=1)) \
        + pd.offsets.MonthEnd(0) + pd.Timedelta(days=lag)
    s = pd.Series(pd.to_numeric(df[value_col], errors="coerce").values, index=avail).sort_index()
    return s[~s.index.duplicated(keep="last")].dropna()


# ---------------- 月度宏观（akshare + 缓存） ----------------
def load_money():
    """M1/M2 同比（央行口径，akshare 东财源），发布滞后 +12d 对齐"""
    df = _cached("money_supply.csv", 20,
                 lambda: __import__("akshare").macro_china_money_supply())
    m1 = _month_series(df, "货币(M1)-同比增长", 12)
    m2 = _month_series(df, "货币和准货币(M2)-同比增长", 12)
    return m1, m2, str(m1.index.max().date())


def load_monthly_misc():
    """PMI(0d) / PPI(+10d) / 工业增加值(+15d) / 社融增量(+12d) / 新增贷款(+12d)"""
    ak = __import__("akshare")
    out = {}
    try:
        pmi = _cached("pmi.csv", 7, lambda: ak.macro_china_pmi())
        col = next(c for c in pmi.columns if "指数" in c and "制造" in c)
        out["PMI"] = _month_series(pmi, col, 0)
    except Exception as e:
        print("PMI fail:", e)
    try:
        ppi = _cached("ppi.csv", 7, lambda: ak.macro_china_ppi())
        # 东财口径：指数值，同比 = 值 - 100
        col = next(c for c in ppi.columns if c not in ("月份",) and ppi[c].dtype != object) if len(ppi.columns) > 1 else ppi.columns[1]
        out["PPI指数"] = _month_series(ppi, col, 10)
    except Exception as e:
        print("PPI fail:", e)
    try:
        ind = _cached("industrial.csv", 7, lambda: ak.macro_china_industrial_production_yoy())
        dt = pd.to_datetime(ind["日期"], errors="coerce")
        s = pd.Series(pd.to_numeric(ind["今值"], errors="coerce").values, index=dt + pd.Timedelta(days=15)).sort_index().dropna()
        out["工业增加值"] = s[~s.index.duplicated(keep="last")]
    except Exception as e:
        print("工业增加值 fail:", e)
    try:
        sr = _cached("shrzgm.csv", 20, lambda: ak.macro_china_shrzgm())
        out["社融增量"] = _month_series(sr, "社会融资规模增量", 12, date_col="月份")
    except Exception as e:
        print("社融增量 fail:", e)
    try:
        ln = _cached("rmb_loan.csv", 20, lambda: ak.macro_rmb_loan())
        lcol = next(c for c in ln.columns if "贷款" in c and ln[c].dtype != object) if any("贷款" in c for c in ln.columns) else ln.columns[1]
        out["新增贷款"] = _month_series(ln, lcol, 12)
    except Exception as e:
        print("新增贷款 fail:", e)
    return out


def load_margin():
    """两融余额日频（akshare 两融账户统计，≈2013+），T+1 生效；>10% 单日跳变=残缺置 NaN"""
    ak = __import__("akshare")
    df = _cached("margin.csv", 1, lambda: ak.stock_margin_account_info())
    df = df.sort_values("日期")
    bal = pd.to_numeric(df["融资余额"], errors="coerce") + pd.to_numeric(df["融券余额"], errors="coerce")
    s = pd.Series(bal.values, index=pd.to_datetime(df["日期"])).sort_index()
    s = s[~s.index.duplicated(keep="last")]
    return s


def load_treasury():
    """中美国债收益率日频（akshare 新浪源，1990+）"""
    ak = __import__("akshare")
    df = _cached("bond_zh_us.csv", 1, lambda: ak.bond_zh_us_rate())
    t = pd.to_datetime(df["日期"])
    cn = pd.Series(pd.to_numeric(df["中国国债收益率10年"], errors="coerce").values, index=t)
    us = pd.Series(pd.to_numeric(df["美国国债收益率10年"], errors="coerce").values, index=t)
    return cn.dropna()[~cn.dropna().index.duplicated(keep="last")], \
        us.dropna()[~us.dropna().index.duplicated(keep="last")]


def _curl_json(url, referer, timeout=25):
    """东财接口经 curl 调用：Python 客户端的 TLS 握手会被间歇性断开，curl 稳定。"""
    import subprocess
    r = subprocess.run(["curl", "-s", "-m", str(timeout), "-H", "Referer: " + referer,
                        "-H", "User-Agent: Mozilla/5.0", url],
                       capture_output=True, text=True, timeout=timeout + 5)
    if r.returncode != 0 or not r.stdout.strip():
        raise RuntimeError(f"curl exit {r.returncode} {(r.stderr or '')[:80]}")
    return json.loads(r.stdout)


def load_amount():
    """上证指数全历史日K+成交额：①东财 push2his（curl 子进程，多镜像重试，与 Mac 同口径，TTL 7d）
    ②兜底腾讯 newfqkline（第9列=成交额·万元，真口径，TTL 2d——每两天重试一次东财自愈回真源）"""
    def _fetch_em():
        import time as _t
        last = None
        for host in ("push2his.eastmoney.com", "21.push2his.eastmoney.com", "23.push2his.eastmoney.com"):
            for _ in range(2):
                try:
                    url = (f"https://{host}/api/qt/stock/kline/get?secid=1.000001&klt=101&fqt=1"
                           "&lmt=10000&end=20500101&fields1=f1,f2,f3,f4,f5,f6&fields2=f51,f52,f53,f54,f55,f56,f57")
                    d = _curl_json(url, "https://quote.eastmoney.com/")
                    rows = [x.split(",") for x in d["data"]["klines"]]
                    return pd.DataFrame(rows, columns=["trade_date", "open", "close", "high", "low", "vol", "amt"])
                except Exception as e:
                    last = e; _t.sleep(1.5)
        raise last

    def _fetch_tencent():
        rows = []
        import urllib.request
        for y in range(2004, datetime.now(CST).year + 1):
            try:
                url = (f"https://proxy.finance.qq.com/ifzqgtimg/appstock/app/newfqkline/get"
                       f"?param=sh000001,day,{y}-01-01,{y}-12-31,640,qfq")
                req = urllib.request.Request(url, headers={"Referer": "https://gu.qq.com/", "User-Agent": "Mozilla/5.0"})
                d = json.loads(urllib.request.urlopen(req, timeout=15).read())
                node = d["data"]["sh000001"]
                for r in (node.get("qfqday") or node.get("day") or []):
                    if len(r) < 9 or not r[8]:
                        continue
                    rows.append((r[0], float(r[2]), float(r[8]) * 1e4))   # 万元 → 元
            except Exception:
                continue
        if not rows:
            raise RuntimeError("腾讯 newfqkline 无数据")
        df = pd.DataFrame(rows, columns=["trade_date", "close", "amt"])
        return df.drop_duplicates(subset="trade_date", keep="last")   # 年度区间越界会重复，按日期去重

    global AMT_PROXY
    try:
        df = _cached("sh000001_em.csv", 7, _fetch_em)
        AMT_PROXY = False
    except Exception as e:
        print("EM 指数日K失败，降级腾讯 newfqkline（成交额真口径）:", str(e)[:120])
        df = _cached("sh000001_tx.csv", 2, _fetch_tencent)
        AMT_PROXY = False
    df["trade_date"] = pd.to_datetime(df["trade_date"])
    for c in ("close", "amt"):
        df[c] = pd.to_numeric(df[c], errors="coerce")
    return df[["trade_date", "close", "amt"]].sort_values("trade_date").reset_index(drop=True)


# ---------------- 因子与指数（回放算法与 Mac 版逐行对齐） ----------------
MARGIN_BAD = 0
AMT_PROXY = False   # True = 指数成交额为腾讯兜底口径（量×价近似），真实成交额类读数（量比20）须跳过

def build_core():
    global MARGIN_BAD
    margin = load_margin()
    cn10y, us10y = load_treasury()
    em = load_amount()
    misc = load_monthly_misc()
    m1, m2, m_ts = load_money()

    cal = em[em["trade_date"] >= "2004-01-01"].set_index("trade_date").sort_index()
    d = cal.copy()
    for k, lag in [("PMI", 0), ("PPI", 10), ("工业增加值", 15), ("新增贷款", 12), ("社融增量", 12)]:
        if k in misc:
            d[k] = misc[k].reindex(d.index).ffill()
    d["M1同比"] = m1.reindex(d.index).ffill()
    d["M2同比"] = m2.reindex(d.index).ffill()
    d["M1_d3"] = d["M1同比"] - d["M1同比"].shift(63)
    d["M1_M2"] = d["M1同比"] - d["M2同比"]
    d["M1M2_d3"] = d["M1_M2"] - d["M1_M2"].shift(63)

    def _impulse(s):
        return s.rolling(12).sum() / s.shift(12).rolling(12).sum() - 1

    imp_sr = _impulse(misc["社融增量"]) if "社融增量" in misc else None
    imp_ln = _impulse(misc["新增贷款"]) if "新增贷款" in misc else None
    if imp_sr is not None or imp_ln is not None:
        d["信用脉冲"] = (imp_sr.combine_first(imp_ln) if imp_sr is not None else imp_ln).reindex(d.index).ffill()
    else:
        d["信用脉冲"] = np.nan

    mg = margin.reindex(d.index)
    bad = ((mg.pct_change(fill_method=None).abs() > 0.10) & mg.notna())
    MARGIN_BAD = int(bad.sum())
    mg[bad] = np.nan
    d["margin"] = mg.shift(1)
    d["两融60"] = d["margin"].pct_change(60) * 100
    d["量能比"] = d["amt"].rolling(20).mean() / d["amt"].rolling(120).mean()
    d["cn10y"] = cn10y.reindex(d.index).shift(1)
    d["us10y"] = us10y.reindex(d.index).shift(1)
    d["us10y_d60"] = (d["us10y"] - d["us10y"].shift(60)) * 100

    def pscore(s, win=1260, minp=750):
        return s.rolling(win, min_periods=minp).rank(pct=True) * 100

    SC = {c: pscore(d[c]) for c in ["M1同比", "M1_d3", "M1M2_d3", "信用脉冲", "两融60", "量能比"]}
    SC["cn10y"] = 100 - pscore(d["cn10y"])
    SC["us10y_d60"] = 100 - pscore(d["us10y_d60"])

    def comp(spec):
        num = pd.Series(0.0, index=d.index); den = pd.Series(0.0, index=d.index)
        for f, w in spec:
            num += SC[f].fillna(0) * w; den += SC[f].notna().astype(float) * w
        return pd.Series(np.divide(num.values, den.values, out=np.full(len(den), np.nan),
                                   where=den.values > 0), index=d.index)

    jingqi = comp([("M1_d3", .25), ("M1同比", .20), ("M1M2_d3", .20), ("信用脉冲", .35)])
    liudong = comp([("cn10y", .20), ("us10y_d60", .20), ("量能比", .20), ("信用脉冲", .15), ("两融60", .15), ("M1M2_d3", .10)])
    return d, SC, jingqi, liudong, misc, m_ts


def position_ref(ld):
    """仓位参考：流动性指数 ÷ 10（成），并与一年前的同一口径比较"""
    last, day = float(ld.iloc[-1]), ld.index[-1]
    prev = ld.loc[:day - pd.DateOffset(years=1)]
    anchor = round(last / 10, 1)
    return {"score": round(last, 1), "anchor": anchor, "band": f"约 {anchor:.0f} 成",
            "yoy_pp": round((last - float(prev.iloc[-1])) / 10, 2) if len(prev) else None,
            "yoy_base": str(prev.index[-1].date()) if len(prev) else "",
            "date": str(day.date()), "basis": "流动性指数 ÷ 10", "source": "由流动性指数换算"}

BAND = lambda x, lo, mid: ({"label": "收缩", "cls": "dn"} if x < 40 else ({"label": "中性", "cls": "flat"} if x < 60 else {"label": "充裕", "cls": "up"})) if lo == "流" else ({"label": "承压", "cls": "dn"} if x < 40 else ({"label": "震荡", "cls": "flat"} if x < 60 else {"label": "改善", "cls": "up"}))


def last_valid(s):
    s2 = s.dropna()
    if s2.empty: return None, None
    return float(s2.iloc[-1]), str(s2.index[-1].date())


# ---------------- 行情（新浪/akshare，与 Mac 版同口径） ----------------
def fetch_ashare():
    import urllib.request
    codes = {"s_sh000001": "上证指数", "s_sz399001": "深证成指", "s_sz399006": "创业板指", "s_sh000688": "科创50",
             "s_sh000300": "沪深300", "s_sh000016": "上证50", "s_sh000852": "中证1000"}
    url = "https://hq.sinajs.cn/list=" + ",".join(codes)
    req = urllib.request.Request(url, headers={"Referer": "https://finance.sina.com.cn/", "User-Agent": "Mozilla/5.0"})
    out, amt_sh = [], None
    try:
        txt = urllib.request.urlopen(req, timeout=10).read().decode("gbk", "ignore")
        for line in txt.strip().splitlines():
            m = re.search(r's_(s[hz]\d{6})="([^"]*)"', line)
            if not m: continue
            p = m.group(2).split(",")
            if len(p) < 6: continue
            code = m.group(1)
            out.append({"code": code, "name": p[0], "close": float(p[1]), "chg": float(p[2]),
                        "pct": float(p[3]), "amt_yi": round(float(p[5]) / 1e4, 1)})
            if code == "sh000001": amt_sh = float(p[5]) * 1e4
    except Exception as e:
        print("sina ashare fail:", e)
    return out, amt_sh


def fetch_global():
    ak = __import__("akshare")
    items = []
    def col(df, prefer_cn, prefer_en):
        for c in (prefer_cn, prefer_en):
            if c in df.columns: return c
        return df.columns[-1]
    def add(name, code, s, trans):
        s2 = s.dropna().loc["2010-01-01":]
        if s2.empty: return
        last, prev = float(s2.iloc[-1]), float(s2.iloc[-2])
        items.append({"name": name, "code": code, "close": round(last, 2),
                      "pct": round((last / prev - 1) * 100, 2), "date": str(s2.index[-1].date()), "trans": trans})
    TR = {"纳指": 0.166, "费半SOX": 0.145, "英伟达": 0.100, "台积电ADR": 0.125, "中概KWEB": 0.203, "恒指": 0.041}
    try:
        for sym, name in [(".IXIC", "纳指"), (".SOX", "费半SOX")]:
            df = ak.index_us_stock_sina(symbol=sym)
            add(name, sym, pd.Series(df[col(df, "收盘", "close")].values, index=pd.to_datetime(df[col(df, "日期", "date")])).sort_index(), TR[name])
    except Exception as e: print("us idx fail:", e)
    try:
        for sym, name in [("NVDA", "英伟达"), ("TSM", "台积电ADR"), ("KWEB", "中概KWEB")]:
            df = ak.stock_us_daily(symbol=sym)
            add(name, sym, pd.Series(df["close"].values, index=pd.to_datetime(df["date"])).sort_index(), TR[name])
    except Exception as e: print("us stock fail:", e)
    try:
        df = ak.stock_hk_index_daily_sina(symbol="HSI")
        add("恒指", "HSI", pd.Series(df["close"].values, index=pd.to_datetime(df["date"])).sort_index(), TR["恒指"])
    except Exception as e: print("hsi fail:", e)
    try:
        df = ak.index_us_stock_sina(symbol=".DJI")
        add("道指", ".DJI", pd.Series(df[col(df, "收盘", "close")].values, index=pd.to_datetime(df[col(df, "日期", "date")])).sort_index(), None)
    except Exception: pass
    return items


def fetch_dxy():
    import urllib.request
    try:
        req = urllib.request.Request("https://hq.sinajs.cn/list=DINIW",
              headers={"Referer": "https://finance.sina.com.cn/", "User-Agent": "Mozilla/5.0"})
        txt = urllib.request.urlopen(req, timeout=8).read().decode("gbk", "ignore")
        v = txt.split('"')[1].split(",")[0]
        return {"name": "美元指数DXY", "code": "DINIW", "close": float(v), "pct": None, "date": NOW(), "trans": None}
    except Exception:
        return None


def _breadth_page(page, tries=3):
    """新浪 hs_a 的一页（100 只）；接口偶尔返回空内容，失败时稍等再试"""
    import time
    import urllib.request
    url = ("https://vip.stock.finance.sina.com.cn/quotes_service/api/json_v2.php/"
           f"Market_Center.getHQNodeData?page={page}&num=100&sort=symbol&asc=1&node=hs_a")
    req = urllib.request.Request(url, headers={"Referer": "https://finance.sina.com.cn/", "User-Agent": "Mozilla/5.0"})
    for i in range(tries):
        try:
            return json.loads(urllib.request.urlopen(req, timeout=12).read().decode("gbk", "ignore"))
        except Exception:
            if i == tries - 1:
                raise
            time.sleep(1 + i)


def fetch_breadth(max_pages=80):
    """全市场涨跌家数：逐页扫到空页为止；有一页取不到就整体放弃，不拿半截结果当全市场"""
    pct, page = [], 1
    try:
        while page <= max_pages:
            rows = _breadth_page(page)
            if not rows:
                break
            pct += [float(r.get("changepercent") or 0) for r in rows]
            page += 1
    except Exception as e:
        print(f"breadth fail at page {page}:", e)
        return None
    if not pct:
        return None
    up, dn, total = sum(p > 0 for p in pct), sum(p < 0 for p in pct), len(pct)
    return {"up": up, "down": dn, "flat": total - up - dn, "total": total,
            "ratio": round(up / dn, 2) if dn else None, "up_pct": round(up / total * 100, 2),
            "zt": sum(p >= 9.8 for p in pct), "dt": sum(p <= -9.8 for p in pct),
            "up5": sum(p >= 5 for p in pct), "dn5": sum(p <= -5 for p in pct),
            "pages": page - 1, "ts": NOW()}


def fetch_boards_breadth():
    import urllib.request as _u
    H = {"Referer": "https://finance.sina.com.cn/", "User-Agent": "Mozilla/5.0"}
    try:
        txt = _u.urlopen(_u.Request("https://vip.stock.finance.sina.com.cn/q/view/newSinaHy.php", headers=H), timeout=8).read().decode("gbk", "ignore")
        body = txt[txt.index("{"):].rstrip().rstrip(";")
        d = json.loads(body)
        pcts = [(v.split(",")[1], float(v.split(",")[5])) for v in d.values()]
        up = sum(1 for _, x in pcts if x > 0); dn = sum(1 for _, x in pcts if x < 0)
        hi = max(pcts, key=lambda x: x[1]); lo = min(pcts, key=lambda x: x[1])
        return {"up": up, "down": dn, "total": len(pcts),
                "divergence": round(hi[1] - lo[1], 2), "strongest": hi[0] + " " + format(hi[1], "+.2f") + "%",
                "weakest": lo[0] + " " + format(lo[1], "+.2f") + "%"}
    except Exception as e:
        print("boards breadth fail:", e); return None


# ---------------- 组装 ----------------
def node_factor(name, disp, raw_ts, sc, w, direction):
    return {"name": name, "value": disp, "updated": raw_ts,
            "score": None if sc is None else round(float(sc), 1), "weight": w, "direction": direction}


def fmt_pct(v, d=2): return "—" if v is None else f"{v:+.{d}f}%"
def fmt_f(v, d=2):  return "—" if v is None else f"{v:.{d}f}"


def run_ingest():
    d, SC, jq, ld, misc, m_ts = build_core()
    t = d.index.max()
    jq_v, _ = last_valid(jq)
    _, ld_asof = min((last_valid(d[c])[1], last_valid(d[c])[1]) for c in ["两融60", "量能比", "cn10y", "us10y_d60"])
    ld_seg = ld.loc[:ld_asof].dropna()
    ld_v, ld_last = float(ld_seg.iloc[-1]), str(ld_seg.index[-1].date())
    jq_s, ld_s = round(jq_v, 1), round(ld_v, 1)

    fdef_jq = [("M1同比 3个月变化", d["M1_d3"], .25, "正", "M1_d3", lambda v: fmt_pct(v, 1)),
               ("M1 同比", d["M1同比"], .20, "正", "M1同比", lambda v: fmt_pct(v, 1)),
               ("M1−M2 剪刀差 3个月变化", d["M1M2_d3"], .20, "正", "M1M2_d3", lambda v: fmt_pct(v, 1)),
               ("信用脉冲(12M滚动同比)", d["信用脉冲"], .35, "正", "信用脉冲", lambda v: fmt_pct(v, 1))]
    fdef_ld = [("10Y 国债收益率(水平,逆)", d["cn10y"], .20, "逆", "cn10y", lambda v: fmt_f(v, 3) + "%"),
               ("US10Y 60日变化(逆)", d["us10y_d60"], .20, "逆", "us10y_d60", lambda v: fmt_f(v, 1) + "bp"),
               ("量能比(20日/120日均额)", d["量能比"], .20, "正", "量能比", lambda v: fmt_f(v, 3) + "×"),
               ("信用脉冲(12M滚动同比)", d["信用脉冲"], .15, "正", "信用脉冲", lambda v: fmt_pct(v, 1)),
               ("两融余额 60日变化", d["两融60"], .15, "正", "两融60", lambda v: fmt_pct(v, 2)),
               ("M1−M2 剪刀差 3个月变化", d["M1M2_d3"], .10, "正", "M1M2_d3", lambda v: fmt_pct(v, 1))]

    def breakdown(fdef):
        rows = []
        for name, s, w, dirn, key, fmt in fdef:
            raw, ts = last_valid(s)
            rows.append(node_factor(name, fmt(raw), ts, last_valid(SC[key])[0], w, dirn))
        return rows

    ctx = []
    def _ctx_row(name, s, lag_note, fmt, note):
        if s is None or s.dropna().empty: return
        v, ts = last_valid(s)
        ctx.append({"name": name, "value": fmt(v), "period": ts, "note": note})
    _ctx_row("官方制造业 PMI", misc.get("PMI"), None, lambda v: f"{v:.1f}", "位置展示·逆向特征不进分")
    _ctx_row("PPI 同比(东财口径=指数-100)", misc.get("PPI指数"), None, lambda v: fmt_pct(v - 100, 1), "位置展示·月末IC为负")
    _ctx_row("工业增加值", misc.get("工业增加值"), None, lambda v: f"{v:.1f}%", "位置展示·逆向特征（金十口径，更新滞后）")
    ctx.append({"name": "财新 PMI / 工业利润", "value": "未接入", "period": "—", "note": "后继优化"})

    _, sy_ts = last_valid(d["信用脉冲"])
    _, cn_ts = last_valid(d["cn10y"])
    sources = [
      {"name": "两融余额(东财·akshare)", "status": "ok" if MARGIN_BAD == 0 else "warn",
       "ts": str(pd.to_datetime(d['margin'].dropna().index[-1]).date()),
       "note": "T+1 生效" + (f"；剔除异常跳变点 {MARGIN_BAD} 个（自动置 NaN）" if MARGIN_BAD else "")},
      {"name": "中美国债收益率(sina·akshare)", "status": "ok", "ts": cn_ts, "note": "cn/us 10Y"},
      {"name": "M1/M2(央行·akshare)", "status": "ok", "ts": m_ts, "note": "发布滞后+12d 已对齐"},
      {"name": "社融增量(东财·akshare)", "status": "ok", "ts": sy_ts, "note": "12M 滚动信用脉冲" + ("，缺口由新增贷款脉冲接管" if "新增贷款" in misc else "")},
      {"name": "指数日K+成交额(东财缓存)", "status": "ok", "ts": str(t.date()), "note": "全历史回取+7天滚动刷新"},
      {"name": "A股实时(新浪s_)", "status": "ok", "ts": NOW(), "note": "含全市场涨跌比扫描"},
      {"name": "美股/港股(新浪·akshare)", "status": "ok", "ts": NOW(), "note": "最近收盘口径"},
      {"name": "景气/流动性指数", "status": "ok", "ts": str(t.date()), "note": "滚动5年分位"},
    ]

    state = {
      "meta": {"generated_at": NOW(), "mode": "ingest", "trade_date": str(t.date()),
               "framework_note": "两大指数按滚动 5 年分位打分；仓位参考 = 流动性指数 ÷ 10",
               "ingest_ts": NOW(), "quotes_ts": NOW(),
               "notes": ["数据全部由本机直接抓取（akshare、新浪、东财）"]},
      "weather": {"items": fetch_global() + ([fetch_dxy()] if fetch_dxy() else []),
                  "summary": "风向标口径=最近收盘；传导系数为对上证日度收益的同期相关，固定参数"},
      "ashare": {"indices": [], "amt_total_yi": None, "liangbi20": None},
      "liquidity": {"index": ld_s, "asof": ld_last, "band": BAND(ld_s, "流", ""), "factors": breakdown(fdef_ld),
                    "status_rows": [
                      {"k": "两融余额 60日变化", "v": f"{last_valid(d['两融60'])[0]:+.2f}%"},
                      {"k": "量能比(20/120日)", "v": f"{last_valid(d['量能比'])[0]:.3f}×"},
                      {"k": "10Y 国债收益率", "v": f"{last_valid(d['cn10y'])[0]:.3f}%"},
                      {"k": "US10Y", "v": f"{last_valid(d['us10y'])[0]:.3f}%"},
                      {"k": "上证成交额 20日均/120日均", "v": f"{last_valid(d['amt'].rolling(20).mean() / 1e8)[0]:.0f} 亿 / {last_valid(d['amt'].rolling(120).mean() / 1e8)[0]:.0f} 亿"}]},
      "prosperity": {"index": jq_s, "band": BAND(jq_s, "景", ""), "factors": breakdown(fdef_jq),
                     "context_rows": ctx},
      "position_ref": position_ref(ld_seg),
      "sources": sources,
    }
    a, amt_sh = fetch_ashare()
    state["ashare"]["indices"] = a
    if amt_sh and not AMT_PROXY:
        a20 = d["amt"].dropna().iloc[-20:].mean()
        state["ashare"]["liangbi20"] = round(amt_sh / a20, 3)
    elif AMT_PROXY:
        state["sources"].append({"name": "量比20", "status": "warn", "ts": NOW(),
                                  "note": "指数成交额为腾讯兜底口径（量×价近似），真实量比20 暂停以避免口径混算"})
    amts = {i["name"]: i["amt_yi"] for i in a}
    if "上证指数" in amts and "深证成指" in amts:
        state["ashare"]["amt_total_yi"] = round(amts["上证指数"] + amts["深证成指"], 1)
    br = fetch_breadth()
    if br:
        state["breadth"] = br
        bb = fetch_boards_breadth()
        if bb: state["breadth"]["boards"] = bb
        state["sources"].append({"name": "全市场宽度(新浪 hs_a)", "status": "ok" if br["total"] > 3000 else "warn",
                                  "ts": br["ts"], "note": "涨跌停=±9.8% 口径（日报同源）"})
    try:
        state["policy"] = json.load(open(OUT / "policy.json", encoding="utf-8"))
    except Exception: pass
    json.dump(state, open(OUT / "latest.json", "w", encoding="utf-8"), ensure_ascii=False, indent=1)
    (OUT / "latest.js").write_text("window.__WB_STATE__=" + json.dumps(state, ensure_ascii=False) + ";", encoding="utf-8")

    def pack(s):
        s2 = s.dropna().loc["2010-01-01":]
        return {"dates": [str(x.date()) for x in s2.index], "v": [round(x, 1) for x in s2.values]}
    series = {"meta": {"generated_at": NOW(), "note": "滚动5年分位回放（月频已按发布时滞对齐）"},
              "景气": pack(jq), "流动性": pack(ld),
              "scores": {k: pack(SC[k]) for k in ["M1同比", "信用脉冲", "两融60", "量能比", "cn10y"]}}
    json.dump(series, open(OUT / "series.json", "w", encoding="utf-8"), ensure_ascii=False)
    (OUT / "series.js").write_text("window.__WB_SERIES__=" + json.dumps(series, ensure_ascii=False) + ";", encoding="utf-8")
    print("ingest done", jq_s, ld_s)


def run_quotes():
    f = OUT / "latest.json"
    if not f.exists():
        print("no latest.json, run ingest first"); return
    st = json.load(open(f, encoding="utf-8"))
    st["weather"]["items"] = fetch_global()
    dx = fetch_dxy()
    if dx: st["weather"]["items"].append(dx)
    a, amt_sh = fetch_ashare()
    st["ashare"]["indices"] = a
    if amt_sh and a:
        try:
            d, _, _, _, _, _ = build_core()
            if not AMT_PROXY:
                a20 = d["amt"].dropna().iloc[-20:].mean()
                st["ashare"]["liangbi20"] = round(amt_sh / a20, 3)
        except Exception as e:
            print("liangbi skip:", e)
    amts = {i["name"]: i["amt_yi"] for i in a}
    if "上证指数" in amts and "深证成指" in amts:
        st["ashare"]["amt_total_yi"] = round(amts["上证指数"] + amts["深证成指"], 1)
    st["meta"]["quotes_ts"] = NOW()
    for s in st["sources"]:
        if "新浪" in s["name"]: s["ts"] = NOW()
    json.dump(st, open(f, "w", encoding="utf-8"), ensure_ascii=False, indent=1)
    print("quotes done")


if __name__ == "__main__":
    ap = argparse.ArgumentParser()
    ap.add_argument("--mode", default="ingest", choices=["ingest", "quotes"])
    a = ap.parse_args()
    run_quotes() if a.mode == "quotes" else run_ingest()
