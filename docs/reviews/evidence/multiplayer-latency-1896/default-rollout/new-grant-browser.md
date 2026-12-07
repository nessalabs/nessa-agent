# Desktop sends while a new grant copies existing history

Compared public base `8e9c3bdcaf5fe0e4dab0929021241adab3657273` with integrated candidate `6eec0eabe5f14fadc9fca0b484c8c0ca4a6574a4`.
Both physical gateway hashes and commands are in the raw receipts.

Each session opened two production Chromium windows on signed-out disposable gateways.
The enrolled follower used normal default-selected direct LivePage over a 100 ms RTT, 10 Mbit/s per-connection shaper.
After the watched chat warmed, the origin owner seeded 24 completed turns of 6,144-byte text in a second followed chat and kept it unshared.
The overlap case then shared the new chat and waited for its first Product records page request before clicking Send in the watched window.
The no-new-grant control performed the same preparation and kept the second chat unshared.

| Build | Case | Hot attempts | Paints by 5 s | Hot p95 ms | LivePage witnesses | Full cold coverage | Paint while cold tail absent |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| base | control | 8/8 | 8 | 335.00 | 8 | — | — |
| base | overlap | 8/8 | 0 | censored | 0 | 8 | 0 |
| candidate | control | 8/8 | 8 | 363.20 | 8 | — | — |
| candidate | overlap | 8/8 | 8 | 344.67 | 8 | 8 | 8 |

| Build | Case | Matched worker | Attempts | Hot paints by 5 s | Hot p95 ms |
| --- | --- | --- | ---: | ---: | ---: |
| base | control | primary | 3 | 3 | 267.55 |
| base | control | secondary | 5 | 5 | 335.00 |
| base | overlap | primary | 3 | 0 | censored |
| base | overlap | secondary | 5 | 0 | censored |
| candidate | control | primary | 3 | 3 | 281.02 |
| candidate | control | secondary | 5 | 5 | 363.20 |
| candidate | overlap | primary | 3 | 3 | 344.67 |
| candidate | overlap | secondary | 5 | 5 | 335.99 |

The primary worker ran base overlap, base control, candidate overlap, candidate control.
The secondary worker ran candidate control, candidate overlap, base control, base overlap.

Candidate overlap p95 divided by its no-new-grant p95 was **0.949×** against a 1.25× threshold.
The primary worker measured 1.226×.
The secondary worker measured 0.925×.

The base cold tail was first observed durably 6.439–6.707 s after the hot click across 28 cold Product pages.

The candidate cold tail was first observed durably 6.643–6.913 s after the hot click across 28–29 cold Product pages.

A visible marker must survive two animation frames and pass the fixture's visibility and hit test.
A five-second miss remains in the p95 denominator beyond every observed paint.
The nearest-rank p95 is the largest observed value in these small cells when every send paints.
The receiver's read-only probe checks that the final seeded marker is still absent after the hot paint observation.
After timing, the fixture verifies all 24 origin marker positions in applied order, the final completed turn in the follower's view, and committed grant membership.
The covering LivePage receipt qualifies the exact hot marker position and requires no hot Product page through its durable observation.

## Reproduction

Apply `new-grant-ui-fixture.patch` on either recorded revision, make a disposable Linux Secret Service available, and build `cargo build --locked -p nessa-server --bin nessa`.
Run the patched entry point in the worker order above. Set SAMPLES to 3 on the primary worker and 5 on the secondary.
The archived command files use the same driver and record the scratch filename when it was used.

```sh
SAMPLES=3
MCP_LIVE_NESSA=target/debug/nessa node verification/desktop/scripts/two-window-chat.mjs --route retained --carrier live --default-carrier --transport direct --workload message --new-grant overlap --new-grant-turns 24 --samples "$SAMPLES" --sessions "$SAMPLES" --binary-revision SHA --output overlap.json
MCP_LIVE_NESSA=target/debug/nessa node verification/desktop/scripts/two-window-chat.mjs --route retained --carrier live --default-carrier --transport direct --workload message --new-grant control --new-grant-turns 24 --samples "$SAMPLES" --sessions "$SAMPLES" --binary-revision SHA --output control.json
```

[Raw matched sessions, exact overlay, commands, exits and rollup](new-grant-browser.tar.gz) · [Native page-hold probe and matched logs](new-grant-native.tar.gz) · [Combined release with the paint change](visible-user-text/README.md)
