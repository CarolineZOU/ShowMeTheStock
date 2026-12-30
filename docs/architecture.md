# Architecture

```
wb-app (Tauri window)          optional
  └─ wb-api (axum, 127.0.0.1:8321)
       ├─ pages in assets/, compiled into the binary
       ├─ JSON files in the output folder, written by the Python jobs
       ├─ ledger, watchlist and settings       wb-store
       ├─ live sector and index quotes         wb-upstream
       └─ Python jobs, one at a time           wb-pipeline
```

| Crate | Role |
|---|---|
| `wb-config` | Folders and environment variables |
| `wb-model` | Serde types for the JSON files; the tests use them to check the sample data |
| `wb-store` | Atomic writes, timestamped backups, file locks |
| `wb-upstream` | Live quotes from Eastmoney, with Sina as fallback |
| `wb-pipeline` | Runs a Python job with a timeout and keeps the end of its log |
| `wb-api` | Routes, static pages, origin check on POST requests |
| `wb-app` | Desktop window; finds a free port and reuses a running server of the same version |

## Python jobs

`pipelines/public/pipeline_main.py --mode <mode>`:

| Mode | Output |
|---|---|
| `ingest` | `latest.json`, `series.json`: macro factors and index data |
| `quotes` | Updates the quotes inside `latest.json` |
| `positions` | `positions.json`: indicators and alerts for current holdings |
| `reco` | `reco.json`: ETF and stock screens, alpha scores, replay |

`alpha_health.py` runs every alpha on synthetic prices and records which ones give a usable ranking. The alpha page shows that result as a badge.
