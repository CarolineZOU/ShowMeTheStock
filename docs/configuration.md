# Configuration

Everything is set through environment variables. All of them are optional.

| Variable | Meaning | Default |
|---|---|---|
| `WB_PORT` | Server port | `8321` |
| `WB_DATA_DIR` | Data folder | macOS `~/Library/Application Support/ShowMeTheStock`, Windows `%LOCALAPPDATA%\ShowMeTheStock`, Linux `~/.local/share/ShowMeTheStock` |
| `WB1_HOST_OUT_DIR` | Folder for the JSON files | `<data folder>/out` |
| `WB_HOME` | Folder for the ledger and watchlist | the data folder |
| `WB_LEDGER`, `WB_WATCHLIST` | Exact file paths, if they live elsewhere | inside `WB_HOME` |
| `WB1_HOST_PIPELINE_DIR` | Folder with the Python jobs | `pipelines/public` |
| `WB_PIPELINE_PROGRAM` | Program that runs a job | `python3` |
| `WB_PIPELINE_ARGS` | Arguments separated by `;`, with `{mode}` as placeholder | `<pipeline folder>/pipeline_main.py;--mode;{mode}` |
| `WB_PIPELINE_TIMEOUT` | Job time limit in seconds | `600` |
| `WB_LIVE_TTL` | Cache time for live quotes in seconds | `60` |
| `WB_EXTERNAL_FETCH` | Set to `0` to turn off live quotes | `1` |
| `WB_REPORT_DIR` | Optional folder of your own reports, named `宏观分析日报-<date>.html`. The macro page links to the latest one | `reports` inside `WB_HOME` |

To run the jobs from a virtual environment, point `WB_PIPELINE_PROGRAM` at its `python`.

A job started by hand writes to `state/` in the repository unless `WB1_HOST_OUT_DIR` is set. Set it to the same folder for the server and the job.

## Optional data sources

`pipelines/providers/` has two adapters that need your own account. They read credentials from environment variables only.

- `futu_opend.py` adds turnover data from a running Futu OpenD client (`FUTU_OPEND_HOST`, `FUTU_OPEND_PORT`).
- `tdx_mcp.py` calls a TongdaXin MCP server (`TDX_MCP_URL`, `TDX_MCP_TOKEN`).
