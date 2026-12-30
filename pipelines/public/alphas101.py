# -*- coding: utf-8 -*-
"""101 Formulaic Alphas（Kakushadze 2015, arXiv:1601.00991）的公式解释器。

公式文本只有一份，在 assets/alphas.json（页面显示的也是它）。这里把公式解析成语法树，
再在「日期 × 股票」的面板上求值。所有时间序列算子只用当日及以前的数据。

与论文的差异：
- rank / scale 的截面是本项目的龙头股池，不是全市场；
- 论文区分 sector / industry / subindustry，这里只有一级行业，三者按同一分组去均值；
- vwap 优先用 成交额 / 成交量，没有成交额时用 (high + low + close) / 3 近似；
- 论文把 adv{d} 定义为日均成交额，但公式里拿它和成交量直接比较，这里统一用成交量的 d 日均值；
- #56 需要市值 cap，数据源没有，不计算。
"""
import json, re, warnings

import numpy as np
from numpy.lib.stride_tricks import sliding_window_view

from paths import REPO


class MissingField(Exception):
    """公式用到了数据源没有的字段"""


# ---------------------------------------------------------------- 解析
TOKEN = re.compile(r"\s*(?:(\d*\.\d+|\d+\.?)|([A-Za-z_][A-Za-z_0-9.]*)|(\|\||==|[-+*/^<>?:(),]))")


def tokenize(text):
    text, pos, out = text.strip(), 0, []
    while pos < len(text):
        m = TOKEN.match(text, pos)
        if not m:
            raise SyntaxError(f"无法识别的字符：{text[pos:pos + 12]!r}")
        num, name, op = m.groups()
        out.append(("num", float(num)) if num else ("name", name.lower()) if name else ("op", op))
        pos = m.end()
    return out + [("end", None)]


class Parser:
    """优先级从低到高：?:  ||  < > ==  + -  * /  一元负号  ^"""
    LEVELS = [("||",), ("<", ">", "=="), ("+", "-"), ("*", "/")]

    def __init__(self, text):
        self.toks, self.i = tokenize(text), 0

    def peek(self, *ops):
        kind, val = self.toks[self.i]
        return kind == "op" and val in ops

    def take(self):
        self.i += 1
        return self.toks[self.i - 1]

    def expect(self, op):
        if not self.peek(op):
            raise SyntaxError(f"缺少 {op!r}，实际是 {self.toks[self.i]}")
        self.take()

    def parse(self):
        node = self.ternary()
        if self.toks[self.i][0] != "end":
            raise SyntaxError(f"多余内容：{self.toks[self.i]}")
        return node

    def ternary(self):
        cond = self.binary(0)
        if not self.peek("?"):
            return cond
        self.take()
        yes = self.ternary()
        self.expect(":")
        return ("if", cond, yes, self.ternary())

    def binary(self, level):
        if level == len(self.LEVELS):
            return self.unary()
        node = self.binary(level + 1)
        while self.peek(*self.LEVELS[level]):
            op = self.take()[1]
            node = ("bin", op, node, self.binary(level + 1))
        return node

    def unary(self):
        if self.peek("-"):
            self.take()
            return ("neg", self.unary())
        base = self.atom()
        if self.peek("^"):
            self.take()
            return ("bin", "^", base, self.unary())
        return base

    def atom(self):
        kind, val = self.take()
        if kind == "num":
            return ("num", val)
        if kind == "name":
            if not self.peek("("):
                return ("var", val)
            self.take()
            args = [self.ternary()]
            while self.peek(","):
                self.take()
                args.append(self.ternary())
            self.expect(")")
            return ("call", val, args)
        if (kind, val) == ("op", "("):
            node = self.ternary()
            self.expect(")")
            return node
        raise SyntaxError(f"意外的符号：{val!r}")


# ---------------------------------------------------------------- 算子
def _rolling(x, d, fn):
    """对过去 d 天（含当日）的窗口求值；窗口不足或含空值时结果为空"""
    out = np.full(x.shape, np.nan)
    if d <= len(x):
        w = sliding_window_view(x, d, axis=0)
        out[d - 1:] = np.where(np.isnan(w).any(-1), np.nan, fn(w))
    return out


def _delay(x, d):
    out = np.full(x.shape, np.nan)
    if d < len(x):
        out[d:] = x[:len(x) - d]
    return out


def _rank(x):
    """截面百分位排名，取值 (0, 1]，并列取平均"""
    out = np.full(x.shape, np.nan)
    for t, row in enumerate(x):
        ok = ~np.isnan(row)
        v = row[ok]
        if len(v):
            below = (v[:, None] > v[None, :]).sum(1)
            ties = (v[:, None] == v[None, :]).sum(1)
            out[t, ok] = (below + (ties + 1) / 2) / len(v)
    return out


def _scale(x):
    total = np.nansum(np.abs(x), axis=1, keepdims=True)
    return np.where(total > 0, x / np.where(total > 0, total, 1), np.nan)


def _cov(a, b, d):
    ok = ~(np.isnan(a) | np.isnan(b))
    a, b = np.where(ok, a, np.nan), np.where(ok, b, np.nan)
    out = np.full(a.shape, np.nan)
    if d <= len(a) and d >= 2:
        wa, wb = sliding_window_view(a, d, axis=0), sliding_window_view(b, d, axis=0)
        da, db = wa - wa.mean(-1, keepdims=True), wb - wb.mean(-1, keepdims=True)
        out[d - 1:] = (da * db).sum(-1) / (d - 1)
    return out


def _corr(a, b, d):
    ok = ~(np.isnan(a) | np.isnan(b))
    a, b = np.where(ok, a, np.nan), np.where(ok, b, np.nan)
    va, vb = _cov(a, a, d), _cov(b, b, d)
    # 窗口内没有波动时相关系数没有定义；阈值滤掉浮点误差造成的假波动
    flat = (va <= 1e-18 * (1 + _rolling(a * a, d, lambda w: w.mean(-1)))) | \
           (vb <= 1e-18 * (1 + _rolling(b * b, d, lambda w: w.mean(-1))))
    out = _cov(a, b, d) / np.sqrt(np.where(flat, np.nan, va) * np.where(flat, np.nan, vb))
    return np.clip(out, -1, 1)


def _decay_linear(x, d):
    w = np.arange(1, d + 1, dtype=float)          # 越近权重越大
    return _rolling(x, d, lambda v: (v * w).sum(-1) / w.sum())


TS = {
    "ts_min": lambda w: w.min(-1), "ts_max": lambda w: w.max(-1),
    "ts_argmax": lambda w: w.argmax(-1) + 1.0, "ts_argmin": lambda w: w.argmin(-1) + 1.0,   # 1 = 最早，d = 当日
    "ts_rank": lambda w: ((w < w[..., -1:]).sum(-1) + ((w == w[..., -1:]).sum(-1) + 1) / 2) / w.shape[-1],
    "sum": lambda w: w.sum(-1), "product": lambda w: w.prod(-1), "stddev": lambda w: w.std(-1, ddof=1),
}
POINT = {"abs": np.abs, "sign": np.sign, "log": lambda x: np.log(np.where(x > 0, x, np.nan))}


class Panel:
    """fields: {"open"/"close"/"high"/"low"/"volume"/"vwap": 日期 × 股票 的数组}；groups: 每只股票的行业"""

    def __init__(self, dates, codes, fields, groups):
        self.dates, self.codes, self.groups = list(dates), list(codes), np.array(groups)
        self.f = {k: np.asarray(v, dtype=float) for k, v in fields.items()}
        self.f["returns"] = self.f["close"] / _delay(self.f["close"], 1) - 1
        self.cache = {}

    @classmethod
    def from_rows(cls, rows_by_code, group_of):
        """rows_by_code: {代码: [(date, open, close, high, low, vol, amount 或 None), ...]}"""
        codes = sorted(rows_by_code)
        dates = sorted({r[0] for rows in rows_by_code.values() for r in rows})
        at = {d: i for i, d in enumerate(dates)}
        raw = np.full((6, len(dates), len(codes)), np.nan)
        for j, c in enumerate(codes):
            for r in rows_by_code[c]:
                raw[:, at[r[0]], j] = [np.nan if v is None else v for v in (tuple(r[1:7]) + (None,))[:6]]
        o, c_, h, l, v, amt = raw
        for i in range(1, len(dates)):            # 停牌日：价格沿用前收，成交量记 0
            gap = np.isnan(c_[i]) & ~np.isnan(c_[i - 1])
            for a in (o, c_, h, l):
                a[i, gap] = c_[i - 1, gap]
            v[i, gap] = 0
        typical = (h + l + c_) / 3
        with np.errstate(all="ignore"):
            vwap = amt / v
            # 成交量的单位可能是股或手（100 股），用离典型价最近的一个
            vwap = np.where(np.abs(vwap / 100 / typical - 1) < 0.2, vwap / 100, vwap)
            vwap = np.where(np.abs(vwap / typical - 1) < 0.2, vwap, typical)
        return cls(dates, codes, dict(open=o, close=c_, high=h, low=l, volume=v, vwap=vwap),
                   [group_of(c) for c in codes])

    # ---- 求值
    def var(self, name):
        if name in self.f:
            return self.f[name]
        if re.fullmatch(r"adv\d+", name):
            return self.f.setdefault(name, _rolling(self.f["volume"], int(name[3:]), lambda w: w.mean(-1)))
        raise MissingField(name)

    def arr(self, node):
        v = self.ev(node)
        return v if isinstance(v, np.ndarray) else np.full(self.f["close"].shape, float(v))

    def ev(self, node):
        kind = node[0]
        if kind == "num":
            return node[1]
        if kind == "var":
            return self.var(node[1])
        if kind == "neg":
            return -self.ev(node[1])
        if kind == "if":
            c, a, b = (self.arr(n) for n in node[1:])
            return np.where(np.isnan(c), np.nan, np.where(c != 0, a, b))
        if kind == "bin":
            return self.binop(node[1], self.ev(node[2]), self.ev(node[3]))
        return self.call(node[1], node[2])

    @staticmethod
    def binop(op, a, b):
        if op == "+": return a + b
        if op == "-": return a - b
        if op == "*": return a * b
        if op == "/": return np.divide(a, np.where(np.asarray(b) == 0, np.nan, b))
        if op == "^": return np.power(a, b)
        res = {"<": np.less, ">": np.greater, "==": np.equal}[op](a, b) if op != "||" else \
            (np.asarray(a) != 0) | (np.asarray(b) != 0)
        return np.where(np.isnan(a) | np.isnan(b), np.nan, res.astype(float))

    def call(self, fn, args):
        if fn == "indneutralize":
            x, out = self.arr(args[0]), np.full(self.f["close"].shape, np.nan)
            for g in np.unique(self.groups):
                cols = self.groups == g
                out[:, cols] = x[:, cols] - np.nanmean(x[:, cols], axis=1, keepdims=True)
            return out
        if fn == "rank": return _rank(self.arr(args[0]))
        if fn == "scale": return _scale(self.arr(args[0]))
        if fn in POINT: return POINT[fn](self.arr(args[0]))
        if fn in ("min", "max"):
            if args[1][0] == "num":               # 论文定义：min(x, d) = ts_min(x, d)
                return _rolling(self.arr(args[0]), int(args[1][1]), TS["ts_" + fn])
            return (np.minimum if fn == "min" else np.maximum)(self.arr(args[0]), self.arr(args[1]))
        if fn == "signedpower":
            x = self.arr(args[0])
            return np.sign(x) * np.abs(x) ** self.ev(args[1])
        d = int(self.ev(args[-1]))                # 论文约定：非整数天数向下取整
        if fn == "correlation": return _corr(self.arr(args[0]), self.arr(args[1]), d)
        if fn == "covariance": return _cov(self.arr(args[0]), self.arr(args[1]), d)
        x = self.arr(args[0])
        if fn == "delay": return _delay(x, d)
        if fn == "delta": return x - _delay(x, d)
        if fn == "decay_linear": return _decay_linear(x, d)
        if fn in TS: return _rolling(x, d, TS[fn])
        raise SyntaxError(f"未知函数：{fn}")

    def alpha(self, n):
        """第 n 号因子的面板；缺字段时抛 MissingField"""
        if n not in self.cache:
            with np.errstate(all="ignore"), warnings.catch_warnings():
                warnings.simplefilter("ignore", RuntimeWarning)      # 全空截面的均值
                x = np.array(self.arr(AST[n]), dtype=float)
            x[~np.isfinite(x)] = np.nan
            self.cache[n] = x
        return self.cache[n]

    def on(self, n, date):
        """{代码: 因子值}，只含有值的股票"""
        row = self.alpha(n)[self.dates.index(date)]
        return {c: float(v) for c, v in zip(self.codes, row) if not np.isnan(v)}


def _uses(node, name):
    return node == ("var", name) or any(_uses(x, name) for x in node if isinstance(x, tuple)) or \
        any(_uses(x, name) for arg in node if isinstance(arg, list) for x in arg)


FORMULAS = {a["n"]: a["formula"] for a in json.loads((REPO / "assets" / "alphas.json").read_text(encoding="utf-8"))["alphas"]}
AST = {n: Parser(f).parse() for n, f in FORMULAS.items()}
COMPUTABLE = sorted(n for n, node in AST.items() if not _uses(node, "cap"))
