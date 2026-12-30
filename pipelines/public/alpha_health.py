# -*- coding: utf-8 -*-
"""用合成行情试算全部因子，给出可用性分级（页面上的徽标用它）。

ok            截面上有差异，可以用来排序
constant      有结果，但试算的每一天所有股票取值都相同
insufficient  没有结果：缺少所需字段、历史不够，或窗口内的相关系数没有定义
error         计算时抛出异常

直接运行会把结果写到 <输出目录>/alpha_health.json。
"""
import json
from datetime import date, datetime, timedelta

import numpy as np

import alphas101

STOCKS, GROUPS, ROWS, SEED, LAST_DAYS = 24, 6, 520, 20260105, 20


def synthetic_panel(seed=SEED, stocks=STOCKS, rows=ROWS):
    """虚构股票的日线：对数正态随机游走，同行业股票共享一部分波动"""
    rng = np.random.default_rng(seed)
    group = np.arange(stocks) % GROUPS
    ret = 0.012 * rng.standard_normal((rows, GROUPS))[:, group] + 0.015 * rng.standard_normal((rows, stocks))
    close = rng.uniform(8, 80, stocks) * np.exp(np.cumsum(ret, axis=0))
    open_ = close * np.exp(0.006 * rng.standard_normal(close.shape))
    high = np.maximum(open_, close) * (1 + np.abs(0.006 * rng.standard_normal(close.shape)))
    low = np.minimum(open_, close) * (1 - np.abs(0.006 * rng.standard_normal(close.shape)))
    volume = 1e6 * np.exp(0.4 * rng.standard_normal(close.shape))
    vwap = low + (high - low) * rng.uniform(0.3, 0.7, close.shape)
    days = [(date(2024, 1, 1) + timedelta(days=i)).isoformat() for i in range(rows)]
    return alphas101.Panel(days, [f"S{i:02d}" for i in range(stocks)],
                           dict(open=open_, close=close, high=high, low=low, volume=volume, vwap=vwap), group)


def grade(panel=None):
    panel = panel or synthetic_panel()
    out = {}
    for n in sorted(alphas101.AST):
        try:
            tail = panel.alpha(n)[-LAST_DAYS:]
        except alphas101.MissingField:
            out[str(n)] = "insufficient"
            continue
        except Exception:
            out[str(n)] = "error"
            continue
        tail = tail[~np.isnan(tail).all(axis=1)]
        if not len(tail):
            out[str(n)] = "insufficient"
        else:
            spread = np.nanmax(tail, axis=1) - np.nanmin(tail, axis=1)
            out[str(n)] = "ok" if (spread > 1e-12).any() else "constant"
    return out


def write(path, generated_at=None):
    result = {"version": 2, "generated_at": generated_at or datetime.now().strftime("%Y-%m-%d %H:%M:%S"),
              "samples": {"stocks": STOCKS, "rows": ROWS}, "alphas": grade()}
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(result, ensure_ascii=False, indent=2), encoding="utf-8")
    return result


if __name__ == "__main__":
    from paths import OUT

    grades = list(write(OUT / "alpha_health.json")["alphas"].values())
    print({k: grades.count(k) for k in ("ok", "constant", "insufficient", "error")})
