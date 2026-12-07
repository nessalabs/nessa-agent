# Send-to-visible latency in two open chat windows

The benchmark sends 256 bytes from the production desktop composer after the sender
and viewer have both rendered the same seed turn. A unique marker identifies each
send. The scripted agent removes provider startup variability. Both browser contexts
use real product sockets and disposable local gateways.

| Route | Origin | Viewer | Link under test |
| --- | --- | --- | --- |
| `owner` | Sender's gateway | Second panel on the same gateway | Viewer WebSocket to origin |
| `retained` | Sender's gateway | Panel on a separately enrolled gateway with a read grant | Follower's native enrollment and product connections to origin |

Each TCP connection has independent full-duplex 10 Mbit/s pacing and 50 ms of
added one-way propagation. These timings model application bytes on loopback.
Bandwidth is per connection. Local browser-to-gateway hops outside that boundary
are unshaped.

## Run

From the checkout whose product binaries and windows you want to exercise, run

```sh
pnpm install --frozen-lockfile
pnpm exec playwright install chromium
cargo build --locked -p nessa-server
node verification/desktop/scripts/two-window-chat.mjs --route owner --samples 1000 --sessions 3 --output /tmp/owner.json
node verification/desktop/scripts/two-window-chat.mjs --route retained --samples 1000 --sessions 3 --output /tmp/retained.json
```

The two commands each build a production window and use bundled Chromium.
Use `--samples 3 --sessions 1` for a short run. `MCP_LIVE_NESSA` selects an
already built server. The report identifies the checkout and hashes the executable.
Pass `--binary-revision SHA` when using a separately built binary so the
report records its source revision. A complete checkpoint replaces the previous
report atomically after each attempted send. An incomplete setup is distinguished
from a completed workload and a missed turn. The exit status is unsuccessful
on a setup error, a miss at five seconds or a p95 above the route target.

## What the report measures

- The sender's click handler records the action before product handling. The sent
  product frame maps the unique marker to its execution ID. A separate origin
  subscription records the arrival of its committed `turn.accepted` event.
  This is an upper bound on commit time.
- Read-only SQLite observations on the retained route record the first observed
  applied position covering the marker's record. Polling and query time contribute
  to its upper bound. The observer never asks the viewer to refresh.
- Local echo and remote paint each require the same marker in a user row, visible
  on two consecutive animation-frame callbacks. A point on the marker must hit
  its row. The second callback is the paint proxy.
- Both page clocks are mapped to Node's monotonic clock for each sample. The
  shortest of five request round trips on each page bounds the offset error.
  `clockUncertaintyMs` sums the two half-widths. Finite values are milliseconds.
- Missing peer paints are right-censored at five seconds. They stay in the
  percentile denominator above all successful deliveries. A null percentile
  means its rank lies among the misses or the sample is empty.

The scripted stream, reconnect burst, slow viewer and competing-history cases
remain tracked in [the benchmark issue](https://github.com/nessalabs/nessa-agent/issues/1896).
