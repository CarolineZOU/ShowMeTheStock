# -*- coding: utf-8 -*-
"""台账导入：解析服务端存下的 upload_bin（CSV / xlsx），结果写到 upload_parsed.json"""
import json, sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import ledger
from paths import OUT

if __name__ == "__main__":
    meta = json.loads((OUT / "upload_meta.json").read_text(encoding="utf-8"))
    rows, skipped = ledger.parse_upload(meta.get("name", ""), (OUT / "upload_bin").read_bytes())
    if not rows:
        sys.exit("没有解析出成交记录：表头至少要有 代码、价格、数量 三列")
    (OUT / "upload_parsed.json").write_text(
        json.dumps({"rows": rows, "count": len(rows), "skipped": skipped}, ensure_ascii=False), encoding="utf-8")
    print(f"parsed {len(rows)} rows, skipped {skipped}")
