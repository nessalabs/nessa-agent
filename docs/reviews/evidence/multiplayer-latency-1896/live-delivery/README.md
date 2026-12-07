# Focused desktop chat delivery

The receiver already had the chat open when a teammate clicked Send. The owner route displayed the turn in another panel on the origin gateway. The retained routes displayed it on a separate enrolled gateway, observed its local SQLite transaction and measured when the user’s text first met the two-frame visibility check.

## Human messages

| Gateway and route | Sends visible by 5 s | p50 | p95 | p99 | Within target | Product record requests before apply |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Main, owner | 1,000/1,000 | 211 ms | 281 ms | 335 ms | 994/1,000 | — |
| Main, retained direct | 1,000/1,000 | 678 ms | 825 ms | 1,328 ms | 28/1,000 | 200 |
| Candidate, retained direct | 1,000/1,000 | 245 ms | 324 ms | 363 ms | 998/1,000 | 0 |
| Main, retained relay | 1,000/1,000 | 676 ms | 793 ms | 1,434 ms | 30/1,000 | 200 |
| Candidate, retained relay | 1,000/1,000 | 246 ms | 330 ms | 393 ms | 998/1,000 | 0 |

The owner target was 350 ms p95. The retained target was 500 ms p95, with zero five-second misses. On each retained main cohort, 40 sends lacked a covering LivePage commit. They remain in the distribution. On the candidate, the SQLite marker position fell within the exact committed LivePage interval for every retained send. Each relay session also verified that its saved direct endpoint refused TCP and measured bytes on the follower-to-relay leg.

Five independent Modal Linux workers each ran four sessions of 50 synthetic 256-byte messages per route. Both directions had 50 ms of added propagation and 10 Mbit/s per TCP connection. On the owner route the receiving browser reached the origin gateway through the shaped link. On the retained routes each browser reached its own gateway locally. The follower-to-origin connection or follower-to-relay connection carried the shaping, and the origin-to-relay registration leg stayed local. This fixture uses production Chromium windows, a scripted provider, a debug Rust binary built without debug information, and disposable peer data. Percentiles are nearest ranks over all sends. Physical-device and production-network timings require their own measurements.

Main was `7f64dcec450087f1daabc213b1ac00dd0019fd6f`. The measured opt-in candidate was `d2efb8e6a4e850e3ef03c4efd9c62667d9820fee`, tree `752b51b72d724c15eb71079ad7725e27ef531410`. It combined one-exchange reads, an established-carrier deadline, faster service of a ready retained page and a cursor-bound trace at the cache writer. The candidate archive includes a Git bundle based on that exact main commit and the benchmark entry point used in the run. The baseline used a pilot observer for direct delivery; it inferred coverage from the end position and Product traffic. The candidate logs the actual cursor interval. The baseline relay setup used an earlier version of the route verifier. Both require a direct refusal. Executable hashes, gateway revision, browser version, clock uncertainty, observed origin and apply times, and the bytes for each message are in the JSON files.

[Matched main measurements and harness](baseline.tar.gz) · [Candidate measurements and harness](candidate.tar.gz) · [Aggregate metrics and executable hashes](summary.json) · [Original two-window baseline](../README.md)

## Reconnect

Three unique messages were committed while the shaped link was cut. Time starts when the link is restored and ends when the final missing user marker is visible in the same pane. In three fresh sessions the old follower took 73.90, 63.65 and 52.44 seconds. The focused-peer retry took 6.47, 5.78 and 7.11 seconds. All three records became durable and appeared once in each session. These are recovery timings across any authorized carrier. The benchmark checks the carrier of each recovered burst record separately.

[Raw reconnect observations](reconnect.tar.gz) · [Focused reconnect fix](https://github.com/nessalabs/nessa-agent/pull/1915)

## Streamed replies

The scripted agent emitted three distinct reply markers 250 ms apart. Each appeared only in the reply. Chromium had to hit the visible text in the agent row on two consecutive frames. The retained candidate also required a covering committed page and zero Product record requests for each marker. Each cell gives observations across three fresh sessions. The small sample describes these trials.

| Gateway and route | Send to first visible reply | Largest gap between visible chunks | Chunks visible by 5 s |
| --- | ---: | ---: | ---: |
| Main, owner | 845–1,315 ms | 346 ms | 9/9 |
| Main, retained direct | 743–1,301 ms | 422 ms | 9/9 |
| Candidate, retained direct | 446–452 ms | 223 ms | 9/9 |
| Main, retained relay | 750–888 ms | 349 ms | 9/9 |
| Candidate, retained relay | 446–488 ms | 175 ms | 9/9 |

Both candidate paths qualified every chunk on LivePage. The old gateway lacked the cursor-interval trace required by the new checker, so its retained rows show user-visible timing with unverified carrier. On the candidate the first chunk appeared 404–412 ms after the earliest observed provider emission on direct and 413–453 ms on relay. Provider observation brackets, per-chunk screen and SQLite measurements, and coalesced updates are in the raw session reports.

Three additional reconnect bursts per path ran on combined candidate `92770939`, which adds the focused retry to `d2efb8e6`. All 18 recovered messages became durable and appeared exactly once. The last missing message appeared 5.88–6.32 s after restore on direct and 6.33–6.94 s on relay. Product record requests preceded each recovered record, and the live-only carrier check correctly flagged those bursts. Ordinary warm sends in the same six sessions qualified on LivePage.

[Stream and reconnect measurements with the matched streaming harness](stream-and-recovery.tar.gz) · [Per-chunk verification](https://github.com/nessalabs/nessa-agent/pull/1914)

## Capability-negotiated desktop default

A separate cohort omitted both native record overrides on two freshly enrolled desktop gateways. It used integrated source `65ab727ce5c8bc91853f2b12cdd747c39301bdd7`, tree `2b66892105819e833ec5914605565505dfd743af`, and the same five-worker, 20-session, 1,000-send design per route. The tested binary combined rollout candidate `52483826`, scheduler `ad573f42` and the cursor-interval trace on base `f3bca003`. The executable hash and exact sources are in the archive.

| Route | Send-to-visible p50 / p95 / p99 | Send-to-SQLite p95 | Visible within 500 ms | Visible within 5 s |
| --- | ---: | ---: | ---: | ---: |
| Retained direct | 319 / 409 / 461 ms | 165 ms | 995/1,000 | 1,000/1,000 |
| Retained relay | 321 / 421 / 562 ms | 167 ms | 981/1,000 | 1,000/1,000 |

Both pooled p95s met the 500 ms target. Four relay workers had p95 between 374 and 394 ms. The fifth had p95 of 562 ms, and its samples remain in the aggregate. All 2,000 updates had an accepted LivePage route, a covering cursor interval and zero Product record requests before durable application. Each relay session verified that its saved direct address refused connections and observed relay traffic.

[Default run, source bundle, commands and raw measurements](default.tar.gz) · [Capability negotiation](https://github.com/nessalabs/nessa-agent/pull/1922) · [Scheduler](https://github.com/nessalabs/nessa-agent/pull/1920)
