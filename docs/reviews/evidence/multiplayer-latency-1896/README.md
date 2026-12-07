# Multiplayer send-to-paint benchmark, issue #1896

Each sample sent one synthetic 256-byte message through the production composer in
a warm window. A second open window watched the same conversation. Each route used
100 ms simulated round-trip time and full-duplex 10 Mbit/s per connection. The
owner route shaped the viewer's product socket to the origin. The retained route
shaped the follower gateway's native transport to the origin.

## Default desktop measurements

The final two-window send-to-visible p95 was 274 ms on the owner, 304 ms on retained direct, and 298 ms on forced relay. All 3,000 messages arrived within five seconds. [Final measurements and reproduction](default-rollout/visible-user-text/README.md) [Default-carrier control](default-rollout/matched-main.md) · [Direct and relay with the new grant scheduler](default-rollout/integrated-retained.md) · [Owner, reply stream and reconnect before the animation change](default-rollout/owner-stream-reconnect.md)

## Results

| Gateway | Route | Attempts / planned | Painted by 5 s | Misses at 5 s | At or below route target | p50 ms | p95 ms | p99 ms | Max clock uncertainty ms |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Main | owner | 1000/1000 | 1000/1000 | 0 | 995/1000 | 203.4 | 265.4 | 301.1 | 1.7 |
| Main | retained | 1000/1000 | 0/1000 | 1000 | 0/1000 | Censored | Censored | Censored | 1.4 |
| #1895 candidate | owner | 1000/1000 | 1000/1000 | 0 | 993/1000 | 201.9 | 264.3 | 314.5 | 1.4 |
| #1895 candidate | retained | 1000/1000 | 1000/1000 | 0 | 4/1000 | 1286.6 | 1366.2 | 1404.8 | 1.2 |

The owner target is 350 ms and the retained target is 500 ms. Percentiles use
nearest rank over all attempted sends. An unobserved paint ranks above all
observed paints. Censored means the percentile rank landed among the five-second
misses. The driver can finish the workload and exit with status 1 when a
paint is missed or p95 exceeds the target. A successful paint is the second consecutive frame at which the marked
user turn was visible. The local echo, origin acceptance observation and durable
apply observation have their own distributions in [rollup.json](rollup.json).

## Provenance

| Gateway | Source revision | Executable SHA-256 |
| --- | --- | --- |
| baseline | `a79f734314be06bf5eeefe731a4954d01fd627f5` | `501713d6f9a91e232e3b6be83e93aef8d6ea140103de7fe74bbbb96b20b8393c` |
| candidate | `2075451e03ebe054a3b6d2520cf4b5c1afbe8268` | `be50f0951236ddbf017451d043d542272ecda5ece7f03c82d4828fad625ac306` |

All runs used benchmark source `085c463001f67835e8471f33e09add404f5490c7`, Node 24.16.0 and
Playwright Chromium 153.0.8010.12. Five Modal Linux x86-64 sandbox clones of
the same filesystem image each had 4 vCPU and 12 GiB configured. The CPU
model was unavailable from the sandbox. Each clone ran the owner baseline,
owner candidate, retained baseline, and retained candidate in that order with
no overlapping workload inside a clone. Each run had 200 sends across two
sessions with disposable gateways and a fresh Secret Service bus per clone.
Each variant and route has 1,000 attempted sends across ten sessions.

The latency observations use a Node monotonic clock. The browser offsets are
estimated from the shortest of five round trips per window. The uncertainty
column is the maximum sum of the two half-widths across a row. Origin acceptance
and durable apply record the first timestamp at which their observers saw the
event or applied position.

## Reproduce a shard

Build the gateway at each source revision using
`CARGO_PROFILE_DEV_DEBUG=0 cargo build --locked -p nessa-server`. Run the
benchmark checkout with the application dependencies and Chromium installed,
using a disposable Secret Service as in the Linux CI action. Run the following
with a fresh output path for each variant and route. The `MCP_LIVE_NESSA`
value points to the corresponding binary.

```sh
MCP_LIVE_NESSA=/path/to/nessa node verification/desktop/scripts/two-window-chat.mjs \
  --route owner --samples 200 --sessions 2 --binary-revision SHA --output owner.json
```

[Benchmark guide](../../../design/multiplayer-latency.md)

[raw-reports.tar.gz](raw-reports.tar.gz) contains one JSON report per clone,
variant, and route. The reports contain synthetic markers and no customer chat
data. To inspect a report, unpack the archive with `tar -xzf raw-reports.tar.gz`.
