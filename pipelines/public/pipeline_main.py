# -*- coding: utf-8 -*-
"""管线统一入口：--mode ingest / quotes / positions / reco（由 Rust 服务以子进程调用）"""
import argparse, sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from paths import OUT

if __name__ == "__main__":
    ap = argparse.ArgumentParser()
    ap.add_argument("--mode", default="ingest", choices=["ingest", "quotes", "positions", "reco"])
    a = ap.parse_args()
    OUT.mkdir(parents=True, exist_ok=True)
    if a.mode in ("ingest", "quotes"):
        import ingest_core as C
        C.run_quotes() if a.mode == "quotes" else C.run_ingest()
    elif a.mode == "positions":
        import positions as P
        P.init(OUT); P.run_positions()
    elif a.mode == "reco":
        import reco as R
        R.run_reco(OUT)
