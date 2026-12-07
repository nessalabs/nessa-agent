# Default-carrier control before the background scheduler changes

The gateway binary came from main at `0726eb70c19eddcc0b8de743e6aab989cc0b5fc4`, after compatible enrolled desktop peers started negotiating LivePage by default. Both carrier overrides were omitted. Five isolated Linux x86-64 cloud workers, each allocated 4 CPUs and 12 GiB, ran four fresh sessions and 200 sends per route. Each retained connection was shaped to 100 ms RTT and 10 Mbit/s.

| Route | Visible by 5 s | Send-to-visible p50 / p95 / p99 | Send-to-durable observation p95 | Within 500 ms |
| --- | --- | --- | --- | ---: |
| Direct | 1,000/1,000 | 313 / 443 / 572 ms | 162 ms | 981 |
| Forced relay | 1,000/1,000 | 308 / 408 / 474 ms | 155 ms | 993 |

All 2,000 markers had a covering LivePage commit, a matching receiver SQLite observation and zero Product record requests before apply. Each forced-relay session recorded direct refusal at the beginning and end. The slowest direct worker had a 522 ms p95. The per-worker numbers and every timed send remain in the archive.

The Chromium driver used the established two-frame visibility observer from the earlier desktop benchmark. Host observations used a common monotonic clock. SQLite polling bounds when the test first observed the record. The binary digest, driver revision, browser version and negotiated path are in each run. The driver’s only rollout change was to omit both carrier overrides. The published equivalent uses `--default-carrier`.

```sh
node verification/desktop/scripts/two-window-chat.mjs \
  --route retained --carrier live --default-carrier --transport direct \
  --samples 200 --sessions 4 --binary-revision "$GATEWAY_SHA" --output direct.json
```

Repeat with `--transport relay`. The five repeats on each route used the same gateway binary (SHA-256 `ba81bb3eae60f28260b957d291b8e016628d5ed5cdb154da71b8968aa519e0a6`). [Raw observations and summary](matched-main.tar.gz)
