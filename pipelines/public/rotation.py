# -*- coding: utf-8 -*-
"""板块轮动快照（server 与 reco 管线共用）
①东财 push2 行业板块（含主力净额，两次重试）→ ②新浪行业兜底（无主力净额）
snapshot = normalize 后落盘 state/rotation_live.json（date 口径当日复用），
reco 管线据此把当日轮动强弱并入龙头排序。
"""
import json
import urllib.request
from datetime import datetime, timezone, timedelta
from pathlib import Path

CST = timezone(timedelta(hours=8))
NOW = lambda: datetime.now(CST).strftime("%Y-%m-%d %H:%M:%S")
TODAY = lambda: datetime.now(CST).strftime("%Y-%m-%d")


def rotation_live():
    """轮动页实时快照：①东财 push2（两次重试，含主力净额）→ ②新浪行业兜底（无主力净额）
    返回 {source, idx, bk}，bk.diff 元素含 f12/f14/f3/f62（rotation.html 直接消费）"""
    EM_SECIDS = "1.000001,0.399001,0.399006,1.000688,1.000300,1.000016,0.399852,2.000922"
    UA = {"Referer": "https://quote.eastmoney.com/", "User-Agent": "Mozilla/5.0"}
    for _ in range(2):
        try:
            u1 = urllib.request.Request("https://push2.eastmoney.com/api/qt/ulist.np/get?fltt=2&invt=2&secids=%s&fields=f2,f3,f4,f6,f12,f14" % EM_SECIDS, headers=UA)
            u2 = urllib.request.Request("https://push2.eastmoney.com/api/qt/clist/get?pn=1&pz=100&po=1&np=1&fltt=2&invt=2&fid=f3&fs=m%3A90%2Bt%3A2&fields=f12,f14,f3,f62", headers=UA)
            d1 = json.loads(urllib.request.urlopen(u1, timeout=5).read())
            d2 = json.loads(urllib.request.urlopen(u2, timeout=5).read())
            if d1.get("data") and d2.get("data"):
                return {"source": "em", "idx": d1["data"], "bk": d2["data"]}
        except Exception:
            continue
    import re as _re
    SINA_UA = {"Referer": "https://finance.sina.com.cn/", "User-Agent": "Mozilla/5.0"}
    req = urllib.request.Request("https://vip.stock.finance.sina.com.cn/q/view/newSinaHy.php", headers=SINA_UA)
    txt = urllib.request.urlopen(req, timeout=8).read().decode("gbk", "ignore")
    body = txt[txt.index("{"):].rstrip().rstrip(";")
    boards = json.loads(body)
    bk = {"diff": [{"f12": k, "f14": v.split(",")[1], "f3": round(float(v.split(",")[5]), 2), "f62": None}
                   for k, v in boards.items()]}
    syms = "s_sh000001,s_sz399001,s_sz399006,s_sh000688,s_sh000300,s_sh000016,s_sz399852,s_sh000922"
    qt = urllib.request.urlopen(urllib.request.Request("https://hq.sinajs.cn/list=" + syms, headers=SINA_UA), timeout=6).read().decode("gbk", "ignore")
    idx = []
    code_map = [("000001", "1"), ("399001", "0"), ("399006", "0"), ("000688", "1"), ("000300", "1"), ("000016", "1"), ("399852", "0")]
    lines = [l for l in qt.strip().splitlines() if '="' in l]
    for (code, mkt), line in zip(code_map, lines):
        p = line.split('="')[1].rstrip('";').split(",")
        idx.append({"f2": float(p[1]), "f3": float(p[3]), "f4": float(p[2]), "f6": float(p[5]) * 1e4,
                    "f12": code, "f14": p[0]})
    return {"source": "sina", "idx": {"diff": idx}, "bk": bk}


def normalize(raw):
    """{source,idx,bk} → 统一快照 {source, asof, date, boards:[{code,name,pct,inflow}]}"""
    diff = (raw.get("bk") or {}).get("diff") or []
    boards = []
    for b in diff:
        try:
            boards.append({"code": b.get("f12"), "name": b.get("f14"),
                           "pct": float(b.get("f3")) if b.get("f3") is not None else None,
                           "inflow": float(b["f62"]) if b.get("f62") is not None else None})
        except (TypeError, ValueError):
            continue
    return {"source": raw.get("source"), "asof": NOW(), "date": TODAY(), "boards": boards}


def get_snapshot(OUT, force=False):
    """当日快照复用，否则重拉并落盘 state/rotation_live.json。失败时回退旧快照，再失败抛异常。"""
    f = Path(OUT) / "rotation_live.json"
    if not force:
        try:
            d = json.load(open(f, encoding="utf-8"))
            if d.get("date") == TODAY() and d.get("boards"):
                return d
        except Exception:
            pass
    try:
        snap = normalize(rotation_live())
        f.parent.mkdir(parents=True, exist_ok=True)
        f.write_text(json.dumps(snap, ensure_ascii=False, indent=1), encoding="utf-8")
        return snap
    except Exception:
        d = json.load(open(f, encoding="utf-8"))  # 拉取失败 → 用旧快照（asof 如实标注时点）
        if d.get("boards"): return d
        raise
