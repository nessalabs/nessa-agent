# Focused shared chat reconnect

Each revision ran three independent sessions per route in two visible production Chromium windows. The origin committed three unique messages while the follower’s link was down. The fixture then restored the link and checked that all three messages reached the existing window once. Both revisions ran at 100 ms RTT and 10 Mbit/s per TCP connection with native carrier settings omitted.

Median third-marker paint on direct moved from **6,308 ms** to **3,019 ms**. Median time to the first reconnect TCP accept moved from **3,407 ms** to **189 ms**.
Median third-marker paint on relay moved from **7,132 ms** to **3,179 ms**. Median time to the first reconnect TCP accept moved from **4,283 ms** to **123 ms**.

| Revision and route | Bursts recovered | Bursts by 5 s | Records committed / durable / planned | Third-marker paint per session, ms | Recovery carrier |
| --- | ---: | ---: | ---: | --- | --- |
| baseline direct | 3/3 | 0/3 | 9/9/9 | 6,576, 6,047, 6,308 | Product 9 |
| baseline relay | 3/3 | 0/3 | 9/9/9 | 6,916, 7,375, 7,132 | Product 9 |
| candidate direct | 3/3 | 3/3 | 9/9/9 | 3,015, 3,019, 3,028 | Product 9 |
| candidate relay | 3/3 | 3/3 | 9/9/9 | 3,228, 3,179, 3,165 | Product 9 |

The candidate gives a previously synced, focused peer one attempt after 200–300 ms. If the peer still cannot be reached, the poller keeps the original 3–4.5 second retry deadline and failure count. A failed original retry enters ordinary bounded exponential backoff.

## Recovery timeline

| Revision and route | Restore to first TCP accept, ms | First TCP accept to first Product head dispatch, ms | First Product head dispatch to first durable observation, ms | Last durable observation to third-marker paint, ms |
| --- | ---: | ---: | ---: | ---: |
| baseline direct | 3,407 | 1,563 | 539 | 111 |
| baseline relay | 4,283 | 1,774 | 534 | 69 |
| candidate direct | 189 | 1,559 | 516 | 57 |
| candidate relay | 123 | 1,778 | 541 | 73 |

Each phase cell is the median across the three bursts. The phases are reported independently. The last-marker interval subtracts an observed SQLite timestamp from the browser paint timestamp. See the raw reports for each socket, every record request and the timestamp for each durable record and paint.

## Extended outage control

An extra candidate session per route held the link down for 1,250 ms after observing the three origin commits. These sessions exercise restoration after the early attempt. The offline socket column lists connections that reached the shaper’s listener while it was offline and were immediately closed there. The fixture could not identify the application request on a socket closed at that point. These two sessions are outside the primary benchmark cohorts.

| Route | Total link outage, ms | Offline socket after cut, ms | First TCP accept after restore, ms | Third-marker paint after restore, ms | Records committed / durable / planned | Recovery carrier |
| --- | ---: | --- | ---: | ---: | ---: | --- |
| direct | 1,364 | 215 | 1,749 | 4,613 | 3/3/3 | Product 3 |
| relay | 1,380 | 301 | 3,029 | 6,090 | 3/3/3 | Product 3 |

Both sessions recovered all three records and displayed each marker once.

The raw archive includes the extended-outage observation patch and runner. Use `run-extended-reconnect.sh` with `extended-outage.patch` and the candidate executable for each route.

## Build and reproduction

| Revision and route | Source commit | Source tree | Gateway executable SHA-256 | Runner exit |
| --- | --- | --- | --- | ---: |
| baseline direct | `9a345158e25b4259a8dea75723c49161577af6d2` | `d037a60a255a2f339d2e46fad15c859a8574b6d0` | `37dee365c64aaa58122e5dcbf34328759bfc2ef7833762347da6e9b263d0c5f7` | 1 |
| baseline relay | `9a345158e25b4259a8dea75723c49161577af6d2` | `d037a60a255a2f339d2e46fad15c859a8574b6d0` | `37dee365c64aaa58122e5dcbf34328759bfc2ef7833762347da6e9b263d0c5f7` | 1 |
| candidate direct | `0fc7f331daba8e45720481ac8a12bb14f806e14c` | `80ba97e93a4cbf52c4bb58bf007d29457d6db6fb` | `91cb4dc5087b147063fe23fb3337825d9282e2418ea24d9cf4e6f1e26bee82b5` | 1 |
| candidate relay | `0fc7f331daba8e45720481ac8a12bb14f806e14c` | `80ba97e93a4cbf52c4bb58bf007d29457d6db6fb` | `91cb4dc5087b147063fe23fb3337825d9282e2418ea24d9cf4e6f1e26bee82b5` | 1 |

Each route reused its 4-vCPU, 12 GiB Modal Linux worker for the candidate. The fixture used Node v24.16.0 and Chromium 153.0.8010.12. The same observation patch ran against both revisions. The raw archive records the patch hash, platform, exact commands and runner output.

On a fresh Linux checkout with app dependencies, Chromium and Secret Service installed, build from the desired source commit and run the archived `run-reconnect.sh` against the checked-out revision.

```sh
CARGO_TARGET_DIR="$PWD/target" CARGO_PROFILE_DEV_DEBUG=0 cargo build --locked --bin nessa
export MCP_LIVE_NESSA="$PWD/target/debug/nessa"
bash /path/to/run-reconnect.sh "$PWD" direct "$(git rev-parse HEAD)" /tmp/reconnect-direct /path/to/fixture-observation.patch
bash /path/to/run-reconnect.sh "$PWD" relay "$(git rev-parse HEAD)" /tmp/reconnect-relay /path/to/fixture-observation.patch
```

[Raw benchmark reports and fixture](raw-reports.tar.gz) · [Machine-readable measurements](measurements.json)

## How to read the trace

- Link restore and the first accepted TCP connection use the same Node monotonic clock. The socket timestamp covers the first connection the shaper accepted after restoration. The fixture has no timing for attempts that were still refused during the outage. Forced relay identifies the follower-to-relay leg. The follower’s saved direct endpoint refused TCP before and after each forced-relay session.
- The code waits for the active peer’s pinned enrollment status, starts Product reads under the stored identity and credential, and resumes the grant subscription from its durable cursor. The first Product record-head dispatch is an upper bound on establishing an authenticated Product session. It is logged before per-record authorization. The fixture has no timestamp for `grants.subscribe` readiness or the individual authorization decision.
- The SQLite probe records the first observation of each marker at or below the durable apply cursor. It polls between browser checks. The observation is an upper bound on the transaction’s commit time. After commit, the existing transcript publisher wakes the browser’s retained subscription.
- The browser paint stamp is the second consecutive animation frame in which the marker is fully visible. The fixture aligns the browser with the Node clock and keeps its sampling uncertainty. The third marker uses the same end point as the previous published benchmark. Each marker was also tracked separately.
- The actual carrier is evaluated for each recovered record. A Product witness requires a Product page request before the durable observation and no covering LivePage commit. A LivePage witness requires an observed acceptance, a covering commit and no Product record request before apply. A runner exit of 1 can occur when it asked for LivePage witnesses during a complete Product recovery. The result counts complete, once-only recovery independently of the carrier.

[Published desktop measurements](../multiplayer-latency-1896/default-rollout/visible-user-text/owner-stream-reconnect.md) · [Peer poller cadence](../../../design/auth/peer-gateways.md#reading-a-peer)
