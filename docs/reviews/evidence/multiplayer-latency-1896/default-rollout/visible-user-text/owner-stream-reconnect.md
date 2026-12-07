# Final desktop owner, reply stream, and reconnect cohorts

Measured the combined release candidate `4984a93aa45681475b3aa019145b393bd8f9d8e6`.
Gateway executable SHA-256 `60e8bd9180f459901bbc0b1aa99e0be99ecd08fa509c33a6a0901079e6ee0dbe`.

All runs used production Chromium windows on isolated 4 vCPU, 12 GiB Linux
workers and a 100 ms RTT, 10 Mbit/s per-connection shaped link. Owner shaped
the viewer's Product socket. Retained direct shaped the follower native
link, and retained relay shaped the follower-to-relay leg with the saved
direct endpoint refused. The retained runner omits the native carrier
settings and lets the gateway pair negotiate their defaults.
Raw reports include the browser, source and executable identities, Node
clock uncertainty, route witnesses and exact commands.

## Owner human turns

1,000/1,000 attempted across 20/20
independent sessions. 1,000 visible by 5 seconds, with
0 misses. 989 observed at or below 350 ms.
The maximum combined sender/viewer clock uncertainty was 1.91 ms.

| Observation | p50 ms | p95 ms | p99 ms |
| --- | ---: | ---: | ---: |
| paint | 196.38 | 273.74 | 351.33 |
| localEcho | 100.50 | 174.70 | 209.20 |
| originObservation | 34.02 | 47.25 | 96.30 |

Paint is the second consecutive animation frame with the marked text
visible. Origin and durable timings are observation upper bounds. A missed
paint stays in the percentile denominator above every observed paint.

## Ordinary assistant stream

Three sessions per route, with three reply markers per turn and two
scripted 250 ms pauses. The full receipt preserves per-marker durable
positions, paint, emission observation brackets and per-turn inter-paint
gaps. The emission column spans the per-marker intervals from
`paint - emitLatest` to `paint - emitEarliest`.

| Route | Sessions | Prompts | Chunks by 5 s | Send→first visible reply ms | Emit→visible interval span ms | Largest inter-paint gap ms | Chunk carrier | Warm user carrier | Exit |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | --- | --- | ---: |
| direct | 3 | 3/3 | 9/9 | 505.52–608.25 | 203.14–551.89 | 294.20 | 9 live | 3 live | 0 |
| relay | 3 | 3/3 | 9/9 | 470.14–509.84 | 172.75–462.08 | 224.60 | 9 live | 3 live | 0 |

## Offline reconnect

Three sessions per route. Each burst commits three unique messages while the
shaped link is disconnected. Recovery starts when the link reopens and ends
with the last missing marker visible in the same window, with every known
marker appearing once. The runner observes backing SQLite positions and
qualifies the carrier of each recovered record independently.

| Route | Sessions | Visible bursts | Origin commits / durable / planned | Last marker from restore ms, by session | Recovery record carrier | Warm user carrier | Exit |
| --- | ---: | ---: | ---: | --- | --- | --- | ---: |
| direct | 3 | 3/3 | 9/9/9 | 6,326.19, 6,224.10, 6,431.32 | 9 product | 3 live | 1 |
| relay | 3 | 3/3 | 9/9/9 | 5,901.05, 6,082.01, 6,794.29 | 9 product | 3 live | 1 |

A successfully recovered burst can produce an exit of 1 when the runner
requested a LivePage witness and observes Product or an unverified carrier.
The row remains in the recovery denominator. Five-second misses and
unqualified carriers remain separate.

All listed fixture reports completed their planned sends.

## Commands

Pin the release checkout and exact executable. Use a disposable Linux
Secret Service and the installed Chromium from the repository fixture.

```sh
MCP_LIVE_NESSA=/path/to/nessa node verification/desktop/scripts/two-window-chat.mjs --route owner --workload message --samples 200 --sessions 4 --binary-revision SHA --output owner.json
MCP_LIVE_NESSA=/path/to/nessa node verification/desktop/scripts/two-window-chat.mjs --route retained --carrier live --default-carrier --transport direct --workload stream --samples 3 --sessions 3 --binary-revision SHA --output stream-direct.json
MCP_LIVE_NESSA=/path/to/nessa node verification/desktop/scripts/two-window-chat.mjs --route retained --carrier live --default-carrier --transport direct --workload reconnect --samples 3 --sessions 3 --binary-revision SHA --output reconnect-direct.json
```

Run five independent owner workers. Repeat both retained commands with
`--transport relay` using fresh output paths. All measured cohorts were
run sequentially within each worker.
