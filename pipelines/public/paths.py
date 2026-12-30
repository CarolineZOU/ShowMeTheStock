# -*- coding: utf-8 -*-
"""输出目录：优先用 WB1_HOST_OUT_DIR（与 Rust 服务共用同一个变量），否则写到 <repo>/state"""
import os
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
OUT = Path(os.environ.get("WB1_HOST_OUT_DIR") or REPO / "state")
