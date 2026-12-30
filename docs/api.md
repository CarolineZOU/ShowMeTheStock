# HTTP API

The server listens on `127.0.0.1` only. A POST request that carries an `Origin` header must come from a local page.

| GET | Returns |
|---|---|
| `/api/health` | Version, folders, age of the data, open issues |
| `/api/state/today` | `latest.json` |
| `/api/history/series` | `series.json` |
| `/api/positions/state` | `positions.json` |
| `/api/reco/state` | `reco.json` |
| `/api/alphas` | Formulas and notes for the 101 alphas |
| `/api/alphas/combo` | The saved combination |
| `/api/rotation/live` | Sector and index quotes, cached for 60 s; `?force=1` skips the cache |
| `/api/ledger` | The trade ledger |
| `/api/report/today` | Latest HTML report in `WB_REPORT_DIR`, or 404 |

| POST | Does |
|---|---|
| `/api/positions/save` | Saves the watchlist |
| `/api/ledger/save` | Saves the ledger |
| `/api/ledger/import` | Parses an uploaded CSV or xlsx file (base64) |
| `/api/reco/settings` | Changes replay and tracking settings |
| `/api/tracking/add`, `/api/tracking/remove` | Edits the tracking list |
| `/api/alphas/combo` | Saves the alpha combination |
| `/api/pipeline/ingest`, `/api/refresh/quotes`, `/api/pipeline/positions`, `/api/pipeline/reco` | Runs a Python job |

A failed job returns status 500 with `error` and the end of the job's `log`. A job that finishes without writing its file returns status 200 with an `error` field.
