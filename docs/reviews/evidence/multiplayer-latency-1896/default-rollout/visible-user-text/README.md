# Multiplayer chat on the default desktop routes

All 3,000 warm user messages reached the other window within five seconds. Each route ran 1,000 sends across 20 sessions, using the production composer and the same two-frame visible-text observer before and after the change. The targets were 350 ms p95 for a second pane on the owner gateway and 500 ms for a pane on an enrolled peer gateway.

| Receiving window | Previous p95 ms | Final p50 ms | Final p95 ms | Final p99 ms | Within route target | By 5 s |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Owner gateway | 415.43 | 196.38 | 273.74 | 351.33 | 989/1,000 | 1,000/1,000 |
| Peer gateway, direct | 472.60 | 235.61 | 304.19 | 343.11 | 998/1,000 | 1,000/1,000 |
| Peer gateway, forced relay | 447.98 | 233.31 | 297.50 | 332.40 | 998/1,000 | 1,000/1,000 |

Every retained marker had a matching SQLite record and a committed LivePage range covering its position. No Product record request preceded those 2,000 applies. The relay's saved direct endpoint refused TCP at the start and end of every session. Send to first observed peer SQLite record was 155.67 ms p95 direct and 154.94 ms relay. From that SQLite observation to paint, paired p95 was 167.80 ms and 158.03 ms. These are polling and browser-frame observations on a shared time base. Their individual percentiles need not sum to the total. [Retained samples and command exits](retained-final.tar.gz) · [Paired timing and per-worker distributions](retained-final.json)

A new user row started at zero opacity during a 240 ms arrival animation. The change shows its text from the first frame and retains its eight-pixel rise. The normal-motion before/after cohorts both used the stricter existing visibility check. All five final owner workers individually met the target. A separate alternating comparison on the same frontend found owner p95 of 375.4 ms with the earlier gateway and 357.1 ms with the later one, across 400 sends per binary. Chromium and WebKit checked the user row's first frame and reduced-motion behavior. [Matched browser diagnosis, CSS, visual states and raw crossover runs](owner-diagnosis.tar.gz) · [Owner control](../owner-stream-reconnect.md) · [Retained controls](../integrated-retained.md)

## Reproduce the release measurement

Use the repository's Linux Secret Service and bundled Chromium setup. Workers used Node 24.16.0, 4 CPUs and 12 GiB of memory. The production sender wrote 256-byte messages. The receiver observed each marker for up to five seconds. The owner route shaped the viewer socket and each enrolled route shaped the active gateway connection to 100 ms RTT and 10 Mbit/s. Both native carrier environment overrides were omitted for the enrolled routes.

The timed source was `4984a93aa45681475b3aa019145b393bd8f9d8e6`, tree `8c2c8a2547cab98373dc92e1ed36bc2db28dd046`. It combines the reviewed #1930 gateway with #1932's user-row CSS. The shipping CSS removes one comment. The native executable SHA-256 was `60e8bd9180f459901bbc0b1aa99e0be99ecd08fa509c33a6a0901079e6ee0dbe`. The source bundle requires the #1930 commit `018fd4f49e51a39c031205b6a5089cfdfe2eb9de`. [Exact measured Git commit](measured-source.bundle)

```sh
git fetch docs/reviews/evidence/multiplayer-latency-1896/default-rollout/visible-user-text/measured-source.bundle refs/heads/verification/1896-grant-with-visible-user-message
git checkout --detach FETCH_HEAD
CARGO_PROFILE_DEV_DEBUG=0 cargo build --locked -p nessa-server --bin nessa
export MCP_LIVE_NESSA="$PWD/target/debug/nessa"
rev=$(git rev-parse HEAD)
node verification/desktop/scripts/two-window-chat.mjs --route owner --samples 200 --sessions 4 --binary-revision "$rev" --output owner.json
for route in direct relay; do
  node verification/desktop/scripts/two-window-chat.mjs --route retained --carrier live --default-carrier --transport "$route" --samples 200 --sessions 4 --binary-revision "$rev" --output "$route.json"
done
```

Repeat five times in independent workers per route. The release rollup uses nearest-rank percentiles over all sends. Keep the five-second misses in the denominator and the worker exit statuses with the raw results. The historical pre-rollout desktop run used an earlier version of the visible-text observer. Its direct/relay p95 of 825/793 ms gives release history. The before/after table above holds the observer fixed. [Historical desktop evidence](../../live-delivery/README.md)

## Scripted reply and recovery

Three fresh sessions per route delivered all 18 scripted reply chunks through LivePage. The first visible reply ranged from 506–608 ms direct and 470–510 ms through the relay. The largest adjacent paint gaps were 294 and 225 ms respectively. A separate link-loss experiment restored all 18 missing messages, each visible once. Each recovered marker arrived via an authorized Product record request. The intentionally live-only carrier assertion returned exit 1 on those recovery runs. The original exits, emission brackets and offline timing boundaries are preserved. [Owner, stream and recovery results](owner-stream-reconnect.md) · [Nine raw reports and commands](owner-stream-reconnect.tar.gz)

The direct stream cohort took longer to show first text than the earlier three-session cohort. A confirmatory run alternated the two frontends on one worker and the same gateway binary, with six fresh sessions per frontend. Send-to-first-visible-reply medians were 447.5 ms before and 432.7 ms after, with ranges of 353.1–462.7 and 396.8–446.6 ms. Median time from the midpoint of the first scripted emission bracket to visible paint was 391.1 and 381.5 ms. All 36 reply chunks had an exact direct LivePage receipt. The small original run’s increase did not recur in this matched direct sample. [Matched direct stream timing, commands and raw reports](direct-stream-crossover.tar.gz)

## Hot chat during a new share

The matched scheduler comparison ran eight independent sessions per build and condition. The old scheduler painted 0/8 foreground sends within five seconds during a new share, against 8/8 at 335.00 ms p95 without it. The new scheduler painted 8/8 at 344.67 ms p95 during the copy, against 8/8 at 363.20 ms without it. Both workers met the 1.25× target, with ratios of 1.226× and 0.925×. Every copy eventually retained all 24 historical turns. [Matched history benchmark and source](../new-grant-browser.md)

On the combined production code, four independent sessions per condition measured 289.60 ms p95 without the new grant and 273.57 ms during the new grant (0.945×). All four foreground messages painted while the cold tail was still absent from peer SQLite. Each copy eventually retained all 24 completed historical turns in order. Each new history had 28–29 Product page requests. These small cohorts supplement the 1,000-send ordinary-route measurements. [Combined-build raw sessions](grant-overlap.tar.gz) · [Scheduling change and baseline](https://github.com/nessalabs/nessa-agent/pull/1930)

The separate follow-scheduling workload painted all 72 foreground messages within 500 ms with one, eight, or nine already-followed chats. The fanout suite, which included up to 50 viewers, recorded all 3,256 eligible healthy viewer receipts, and the unrelated chat had zero projection rebuilds. [Following and catch-up](https://github.com/nessalabs/nessa-agent/pull/1929) · [Slow-viewer fanout](https://github.com/nessalabs/nessa-agent/pull/1924)

## Merged main verification

A fresh build from merged main `65b7d76b77f8d0be90ee6539ff4211f0709ade6b` repeated six sends across two sessions on each route. All 18 paints arrived within five seconds. Both enrolled routes had matching SQLite and LivePage receipts for every send. The only production-source difference from the high-volume measured commit was removal of one CSS comment. The other differences were the browser regression test and its checklist entry. [Exact merged-main reports](merged-main-smoke.tar.gz)
