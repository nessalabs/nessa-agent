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

### Carrier, streaming and reconnect workloads

On the retained route, select `--carrier product|live` and `--transport direct|relay`. The defaults are Product and direct. The relay workload closes the saved direct endpoint and checks that it refuses connections while the shaped relay connection carries traffic. For LivePage the report correlates the SQLite marker position with the authorized carrier and the committed page interval. It counts Product record requests before durable apply. All samples remain in the report when a route witness is missing.

`--workload stream` sends a 256-byte prompt that selects three unique reply markers. The markers occur only in the response. On the retained route the benchmark verifies each chunk’s durable cursor and the carrier that delivered its record. The scripted agent emits them with two 250 ms pauses. Each chunk records its first visible paint and lower and upper bounds on emission at the agent’s output recorder. Subtract the emission bounds from the paint time to obtain the delivery interval. Two markers can appear on the same paint when they arrive together.

`--workload reconnect` first measures an ordinary send, disconnects the viewer’s shaped link and commits three unique messages at the origin using the Product client. It measures from reopening the link to the last marker’s visible paint in the original pane. It also checks all three appear once and records their durable positions on a retained peer. Each offline marker needs its own matching carrier witness after the link reopens. A recovery that succeeds through fallback retains its timings and fails the LivePage qualification. The report keeps recoveries pending for up to two minutes to include the normal failed-peer backoff.

The slow-viewer and competing-history workloads use the gateway and retained scheduling fixtures. [Gateway fanout](https://github.com/nessalabs/nessa-agent/issues/1899) · [Retained scheduling](https://github.com/nessalabs/nessa-agent/issues/1898)
