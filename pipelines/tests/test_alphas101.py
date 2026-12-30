# -*- coding: utf-8 -*-
"""python -m unittest discover pipelines/tests"""
import sys, unittest
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "public"))
import alphas101 as A
from alpha_health import grade, synthetic_panel


def panel(**fields):
    """两行以上的小面板，未给出的字段用收盘价代替"""
    close = np.array(fields.pop("close"), dtype=float)
    base = {k: close for k in ("open", "high", "low", "volume", "vwap")}
    base.update({k: np.array(v, dtype=float) for k, v in fields.items()})
    n = close.shape[1]
    return A.Panel([f"d{i}" for i in range(len(close))], [f"s{i}" for i in range(n)], dict(close=close, **base), [0] * n)


def ev(p, text):
    return p.arr(A.Parser(text).parse())


class ParserTest(unittest.TestCase):
    def test_precedence(self):
        p = panel(close=[[1.0]])
        for text, want in [("1 + 2 * 3", 7), ("-2 ^ 2", -4), ("(1 < 2) ? 5 : 6", 5), ("1 - 2 - 3", -4), ("8 / 4 / 2", 1),
                           ("(0 || 1) ? 2 : 3", 2), ("(1 == 2) ? 2 : (1 > 0) ? 4 : 5", 4)]:
            self.assertEqual(ev(p, text)[0, 0], want, text)

    def test_rejects_broken_formula(self):
        for text in ("rank(close", "1 +", "close close", "a $ b"):
            with self.assertRaises(SyntaxError):
                A.Parser(text).parse()

    def test_all_formulas_parse(self):
        self.assertEqual(sorted(A.AST), list(range(1, 102)))
        self.assertEqual(set(A.AST) - set(A.COMPUTABLE), {56})


class OperatorTest(unittest.TestCase):
    def test_cross_section(self):
        p = panel(close=[[10, 30, 20, 20]])
        np.testing.assert_allclose(ev(p, "rank(close)")[0], [0.25, 1.0, 0.625, 0.625])
        np.testing.assert_allclose(ev(p, "scale(close)")[0], [0.125, 0.375, 0.25, 0.25])

    def test_time_series(self):
        p = panel(close=[[1], [4], [2], [3]])
        for text, want in [("ts_rank(close, 4)", 0.75), ("ts_argmax(close, 4)", 2), ("ts_min(close, 2)", 2), ("sum(close, 3)", 9),
                           ("delta(close, 2)", -1), ("delay(close, 3)", 1), ("decay_linear(close, 3)", (4 + 2 * 2 + 3 * 3) / 6),
                           ("product(close, 2)", 6), ("min(close, 3)", 2), ("min(close, delay(close, 1))", 2), ("sum(close, 2.9)", 5)]:
            self.assertAlmostEqual(ev(p, text)[-1, 0], want, msg=text)
        self.assertTrue(np.isnan(ev(p, "sum(close, 3)")[:2]).all())

    def test_correlation_matches_numpy(self):
        rng = np.random.default_rng(0)
        a, b = rng.normal(size=(30, 3)), rng.normal(size=(30, 3))
        got = ev(panel(close=a, volume=b), "correlation(close, volume, 10)")[-1]
        np.testing.assert_allclose(got, [np.corrcoef(a[-10:, j], b[-10:, j])[0, 1] for j in range(3)])
        self.assertTrue(np.isnan(ev(panel(close=a, volume=np.ones((30, 3))), "correlation(close, volume, 10)")).all())

    def test_indneutralize_is_group_demeaned(self):
        p = panel(close=[[1.0, 3.0, 10.0, 20.0]])
        p.groups = np.array(["a", "a", "b", "b"])
        np.testing.assert_allclose(ev(p, "indneutralize(close, IndClass.sector)")[0], [-1, 1, -5, 5])


class AlphaTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.p = synthetic_panel()

    def test_hand_written_alphas(self):
        f, last = self.p.f, -1
        o, c, h, l, v = (f[k] for k in ("open", "close", "high", "low", "volume"))
        np.testing.assert_allclose(self.p.alpha(101)[last], ((c - o) / (h - l + 0.001))[last])
        np.testing.assert_allclose(self.p.alpha(12)[last], np.sign(v[-1] - v[-2]) * (c[-2] - c[-1]))
        np.testing.assert_allclose(self.p.alpha(6)[last], [-np.corrcoef(o[-10:, j], v[-10:, j])[0, 1] for j in range(o.shape[1])])
        np.testing.assert_allclose(self.p.alpha(23)[last], np.where(h[-20:].mean(0) < h[-1], h[-3] - h[-1], 0), atol=1e-12)

    def test_no_look_ahead(self):
        """删掉最后 60 天重算，之前的因子值必须完全不变"""
        cut = len(self.p.dates) - 60
        raw = {k: self.p.f[k][:cut] for k in ("open", "close", "high", "low", "volume", "vwap")}
        q = A.Panel(self.p.dates[:cut], self.p.codes, raw, self.p.groups)
        for n in A.COMPUTABLE:
            np.testing.assert_allclose(q.alpha(n)[-5:], self.p.alpha(n)[cut - 5:cut], rtol=1e-7, atol=1e-9, err_msg=f"alpha {n}")

    def test_no_alpha_raises(self):
        self.assertNotIn("error", grade(self.p).values())

    def test_from_rows_fills_suspension(self):
        rows = {"a": [("d1", 1, 2, 3, 1, 10, None), ("d2", 2, 3, 4, 2, 10, None)], "b": [("d1", 5, 6, 7, 5, 10, None)]}
        p = A.Panel.from_rows(rows, lambda c: "x")
        self.assertEqual((p.f["close"][1, 1], p.f["volume"][1, 1]), (6, 0))


if __name__ == "__main__":
    unittest.main()
