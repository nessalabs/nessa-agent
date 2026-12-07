# Cold conversation views for enrolled peers

On a shaped direct connection, the sender opened eight conversations to an enrolled peer. The receiving desktop used the Product fallback. Each marker had five seconds to reach the receiver's durable cache and appear in the open Chromium pane. The route, binary revision and per-send observations are in the two raw reports.

| Run | Markers applied and painted | Send-to-visible p50 | Send-to-visible p95 |
| --- | ---: | ---: | ---: |
| [Baseline](baseline.json), ad573f42 | 0/8 | — | — |
| [Candidate](candidate.json), abf506ea | 8/8 | 793 ms | 1,667 ms |

The baseline origin refused the cold peer subscription. The candidate combined the enrolled-view fix with the scheduler in #1920. It recorded eight active shaped connections and all eight durable observations. The Product fallback exceeded the 500 ms warm-chat target. Compatible enrolled desktops negotiate LivePage for the selected chat. The default-carrier cohorts in #1896 measure that path separately.
