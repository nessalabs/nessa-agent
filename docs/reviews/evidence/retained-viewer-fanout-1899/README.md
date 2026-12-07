# Retained viewer fanout cloud receipt

The sender publishes to an origin gateway. A separately enrolled gateway
receives two real conversation grants and reads their retained copies.
One Chromium viewer and the remaining hot Product view subscriptions
receive the active chat from the follower. The other conversation has an
idle view and remains granted. The hot publisher uses fresh marker text and
waits for the healthy views to see the completed turn before its next send.

The native record path used 100 ms RTT and 10 Mbit/s over loopback. The
ordinary viewer proxy was unshaped. The selected slow viewer used a separate
100 ms RTT and 40 kbit/s link. Each condition sent eight measured turns.
The long history starts with 32 completed 2 KiB turns. Each series ran
sequentially on a 4 vCPU, 12 GiB Modal Linux worker. Product and LivePage
used different binary source revisions. Slow-viewer comparisons use each
series' own binary and history profile. Product used the merged indexed
lookup baseline from `f3bca003` and instrumentation at `6d9887f8`.
Default LivePage used the rollout candidate `65ab727c` and the observation
and covering-receipt overlay at `cc35ec98`. The raw cases record exact
source identifiers and executable and harness digests. The observation
and qualification overlays are preserved with the tested candidate bundle. [Raw measurements](cases.json.gz)

The same runner reproduces both routes on their matching gateways. Use the
repo desktop prerequisites, the intended gateway executable in
`MCP_LIVE_NESSA`, and the executable's source SHA for the optional label.

```sh
node verification/desktop/scripts/gateway-viewer-load.mjs --route retained --carrier product --transport direct --viewers 50 --samples 8 --output /tmp/retained-product.json
node verification/desktop/scripts/gateway-viewer-load.mjs --route retained --carrier live --transport direct --viewers 50 --samples 8 --output /tmp/retained-live.json
```

Repeat with `--slow` for the shaped viewer, and with `--history 32` for
long Product history. Product explicitly disables the native record
carrier. The LivePage command exercises the normal negotiated desktop
defaults and requires a covering native receipt. The optional
`--fingerprints-output PATH` enables a separate diagnostic pass.

## Viewer latency

Healthy wire receipts include the browser's Product WebSocket frames and
the typed viewer callbacks. Paint is measured on the one real browser.
Both use the browser click correlated to the Node clock. A durable origin
view cursor and the accepted event's projected cursor bound each sample.

| Carrier | Hot viewers | Seed turns | Slow viewer | Healthy receipts | Healthy receipt p95 / p99 (ms) | Browser paint p95 / p99 (ms) |
| --- | ---: | ---: | --- | ---: | ---: | ---: |
| Product | 1 | 0 | — | 8/8 | 2,868 / 2,868 | 2,939 / 2,939 |
| Product | 10 | 0 | — | 80/80 | 3,084 / 3,095 | 3,152 / 3,152 |
| Product | 50 | 0 | — | 400/400 | 2,886 / 2,909 | 2,971 / 2,971 |
| Product | 50 | 0 | Yes | 392/392 | 2,759 / 2,796 | 2,863 / 2,863 |
| Product | 50 | 32 | — | 400/400 | 2,724 / 3,036 | 2,768 / 2,768 |
| Product | 50 | 32 | Yes | 392/392 | 2,863 / 3,127 | 2,731 / 2,731 |
| LivePage | 50 | 0 | — | 400/400 | 1,212 / 1,289 | 1,227 / 1,227 |
| LivePage | 50 | 0 | Yes | 392/392 | 680 / 752 | 697 / 697 |
| LivePage repeat 2 | 50 | 0 | — | 400/400 | 657 / 719 | 811 / 811 |
| LivePage repeat 2 | 50 | 0 | Yes | 392/392 | 732 / 761 | 764 / 764 |

| Matched slow-viewer pair | Healthy p95 ratio | Healthy p99 ratio | Median all healthy (ms) | Median with slow viewer (ms) |
| --- | ---: | ---: | ---: | ---: |
| Product short | 0.956 | 0.961 | 2,705.0 | 2,534.6 |
| Product long | 1.051 | 1.030 | 2,420.3 | 2,390.2 |
| LivePage short, repeat 1 | 0.561 | 0.584 | 376.3 | 513.7 |
| LivePage short, repeat 2 | 1.113 | 1.059 | 445.9 | 523.5 |

LivePage samples additionally require the focused window's selected direct
record route, an observed durable marker position, a covering `(after, end]`
commit through first browser receipt, and zero Product record requests
through that receipt. The raw rows retain that evidence and the paint time.
The p95/p99 across hot viewers share eight origin turns per session.

## Gateway work and wire bytes

Projection attempts follow the ordinary per-subscription authorization.
Encodes count attempted view payload builds, including those later
suppressed by the sender. The origin cursor difference counts durable
physical records across the measured turns. CPU uses follower process
ticks at 100 Hz, divided by that record count. Visible-change bytes are
the full downstream TCP byte deltas across all hot viewer proxies in each
browser-visible turn window, including the slow path when present. The
record byte column counts native downstream application bytes separately.

| Carrier | Hot viewers | Seed turns | Slow | Origin records | Hot reads / record | Hot encodes / record | Follower CPU s / record | Hot viewer B / visible turn | Record B / visible turn | Idle wakes / reads / encodes |
| --- | ---: | ---: | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Product | 1 | 0 | — | 144 | 0.22 | 0.22 | 0.0042 | 6,939 | 42,442 | 0 / 0 / 0 |
| Product | 10 | 0 | — | 148 | 2.16 | 2.16 | 0.0264 | 69,432 | 42,597 | 0 / 0 / 0 |
| Product | 50 | 0 | — | 148 | 10.79 | 10.79 | 0.1341 | 345,744 | 42,559 | 0 / 0 / 0 |
| Product | 50 | 0 | Yes | 148 | 10.77 | 10.77 | 0.1350 | 343,786 | 40,896 | 0 / 0 / 0 |
| Product | 50 | 32 | — | 152 | 10.15 | 10.15 | 0.4005 | 4,462,270 | 40,691 | 0 / 0 / 0 |
| Product | 50 | 32 | Yes | 152 | 10.11 | 10.11 | 0.3997 | 4,347,334 | 41,506 | 0 / 0 / 0 |
| LivePage | 50 | 0 | — | 150 | 10.59 | 10.26 | 0.1709 | 340,388 | 17,446 | 0 / 0 / 0 |
| LivePage | 50 | 0 | Yes | 152 | 10.50 | 10.20 | 0.1809 | 337,711 | 16,768 | 0 / 0 / 0 |
| LivePage repeat 2 | 50 | 0 | — | 144 | 10.99 | 10.65 | 0.1725 | 339,874 | 17,490 | 0 / 0 / 0 |
| LivePage repeat 2 | 50 | 0 | Yes | 142 | 11.19 | 10.85 | 0.2039 | 339,819 | 18,194 | 0 / 0 / 0 |

The separate 50-viewer fingerprint rehearsal recorded 571 encodes. It fingerprints the generated view payload and the existing presentation key (excluding the view revision and server clock). The envelope still contains the individual subscription ID. These all use one authorized panel principal. Within a cursor, 6 encodes repeated an exact view digest and 565 repeated a stable key digest after their first occurrence. The largest same-cursor groups contained 2 exact-view matches and 134 stable-key matches. Timing and CPU in this diagnostic include the fingerprinting work.

Every listed case qualified. All ten cohorts had zero idle wakes,
projection attempts and encodes. Each matched 50-viewer p95 ratio cleared
the 1.20 target in the sampled sessions. The LivePage short-history median
increased in both slow-viewer comparisons. The first all-healthy LivePage
session included two slow receives before the durable apply, which explains
the lower p95 in its slow-viewer comparison. The second, reverse-order
comparison showed an 11.3% p95 increase.

The measured indexed lookup and scoped retained progress path stay in place.
The diagnostic distinguishes shared stable presentation content from the
nearly always distinct full view bytes. These data leave per-stage CPU
attribution unmeasured. The measured slow-viewer criteria give no basis to
change viewer-specific authorization, reuse full wire frames, or change the
runtime in this PR.
