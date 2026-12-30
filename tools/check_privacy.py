#!/usr/bin/env python3
"""扫描仓库文本文件，阻止个人路径/密钥进入公开仓库。

可选私有词表：internal/scan-patterns.txt（每行一个，本地存在时生效；不随公开仓库分发）。
"""
from __future__ import annotations

import os
import re
import subprocess
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
SKIP_DIRS = {".git", "target", "internal", "legacy", "node_modules", ".idea", ".vscode"}

# 拼接构造，避免本文件自身命中
PATTERNS = [
    r"github_" + r"pat_[A-Za-z0-9_]{20,}",
    r"gh" + r"p_[A-Za-z0-9]{20,}",
    r"AKIA" + r"[0-9A-Z]{16}",
    r"/Us" + r"ers/[A-Za-z0-9._-]+/",
    r"-----BEGIN [A-Z ]*PRIVATE KEY-----",
]
COMPILED = [re.compile(p) for p in PATTERNS]


def tracked_files() -> list[str]:
    try:
        out = subprocess.check_output(["git", "ls-files"], cwd=ROOT, text=True)
        return [line.strip() for line in out.splitlines() if line.strip()]
    except Exception:
        files = []
        for dirpath, dirnames, filenames in os.walk(ROOT):
            dirnames[:] = [d for d in dirnames if d not in SKIP_DIRS]
            for name in filenames:
                files.append(os.path.relpath(os.path.join(dirpath, name), ROOT))
        return files


def private_words() -> list[str]:
    path = os.path.join(ROOT, "internal", "scan-patterns.txt")
    if not os.path.exists(path):
        return []
    words = []
    for line in open(path, encoding="utf-8"):
        line = line.strip()
        if line and not line.startswith("#") and ":" not in line:
            words.append(line)
    return words


def main() -> int:
    words = private_words()
    hits: list[str] = []
    for rel in tracked_files():
        if any(rel.startswith(d + "/") or rel == d for d in SKIP_DIRS):
            continue
        full = os.path.join(ROOT, rel)
        try:
            text = open(full, encoding="utf-8", errors="ignore").read()
        except Exception:
            continue
        for i, line in enumerate(text.splitlines(), 1):
            for pattern in COMPILED:
                if pattern.search(line):
                    hits.append(f"{rel}:{i}: {pattern.pattern}")
            for word in words:
                if word in line:
                    hits.append(f"{rel}:{i}: [private] {word}")
    if hits:
        print("privacy check FAILED:")
        for h in hits[:50]:
            print(" ", h)
        return 1
    print("privacy check OK")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
