# Focused retained chat retry after link restoration, issue #1941

When the link reopened just after the first rejected socket, median time to the next accepted TCP fell from 3,453 to 683 ms on direct and from 3,301 to 704 ms on forced relay. Three sessions per route and build were measured.

## Original reconnect workload

Each route used two visible production Chromium windows and three offline messages per burst at 100 ms RTT and 10 Mbit/s per TCP connection. The link reopened as soon as the origin had committed the three messages and the fixture had checked the viewer. The result counts the first TCP socket the shaper kept after restoration. The forced-relay fixture verified the saved direct endpoint refused TCP.

| Build and route | Complete bursts | Committed / durable records | Actual carrier | Restore to first accepted TCP, ms | Median, ms | Restore to final paint, ms |
| --- | ---: | ---: | --- | --- | ---: | --- |
| baseline-direct | 3/3 | 9 / 9 | Product 9 | 150 / 197 / 117 | 150 | 1,761 / 1,826 / 1,726 |
| baseline-relay | 3/3 | 9 / 9 | Product 9 | 135 / 96 / 58 | 96 | 2,064 / 2,014 / 1,971 |
| candidate-direct | 3/3 | 9 / 9 | Product 9 | 178 / 144 / 179 | 178 | 1,796 / 1,754 / 1,797 |
| candidate-relay | 3/3 | 9 / 9 | Product 9 | 150 / 125 / 170 | 150 | 2,064 / 1,776 / 2,039 |

Six separate baseline bursts traced the original timing. In these runs the link reopened before the first retry reached the shaper, and every early pinned status succeeded. The natural tail did not recur in this sample.

## Restore after the first rejected socket

The controlled workload holds the link offline until the shaper accepts and immediately destroys a follower TCP socket, then restores the link after verifying the offline messages. This exposes the interval between the early attempt and the original retry. These bursts have a separate denominator from the original workload.

| Build and route | Complete bursts | Committed / durable records | Actual carrier | Close to restore, ms | Restore to first accepted TCP, ms | Median, ms | Restore to final paint, ms |
| --- | ---: | ---: | --- | --- | --- | ---: | --- |
| missed-baseline-direct | 3/3 | 9 / 9 | Product 9 | 2 / 2 / 2 | 3,726 / 2,812 / 3,453 | 3,453 | 5,349 / 4,447 / 5,084 |
| missed-baseline-relay | 3/3 | 9 / 9 | Product 9 | 3 / 2 / 2 | 3,270 / 3,301 / 3,790 | 3,301 | 5,151 / 5,197 / 5,665 |
| missed-candidate-direct | 3/3 | 9 / 9 | Product 9 | 2 / 2 / 2 | 653 / 700 / 683 | 683 | 2,263 / 2,331 / 2,343 |
| missed-candidate-relay | 3/3 | 9 / 9 | Product 9 | 3 / 2 / 2 | 631 / 704 / 709 | 704 | 2,551 / 2,601 / 2,575 |

## What happened on the scheduler

The exact main baseline is `5072008811a6a3426feee040b6f932cb0ab893a4`. A caught-up focused follow that loses its transport writes an unreachable report and returns a reconnect pace. The poller draws one jitter value for a 250 ms early wait and the original 3,750 ms wait. When an early attempt still cannot reach the peer, the poller retains the absolute original deadline and the failure count. A mid-gap restoration is an external link event, and the baseline scheduler still wakes on the retained deadline. [Scheduler source](https://github.com/nessalabs/nessa-agent/blob/5072008811a6a3426feee040b6f932cb0ab893a4/crates/nessa-peer-gateways/src/infrastructure/poller.rs#L178-L256)

| Diagnostic | Session | Lost follow | Early due | Early dial | Rejected socket closed | Link restored | Early failure | Planned original deadline | Follow-up admitted | Original retry admitted | First accepted TCP after restore |
| --- | ---: | ---: | ---: | ---: | --- | ---: | --- | ---: | ---: | ---: | ---: |
| traced-candidate-control-direct | 1 | 1 | 268 | 274 | 275 | 277 | 281 Status(Handshake(InvalidProof)) | 4,017 | 951 | — | 679 |
| traced-candidate-control-relay | 1 | 1 | 277 | 283 | 284 | 286 | 286 Status(Io(ConnectionReset)) | 4,148 | 977 | — | 696 |
| traced-control-direct | 1 | 1 | 221 | 231 | 232 | 234 | 244 Status(Handshake(InvalidProof)) | 3,308 | — | 3,309 | 3,085 |
| traced-control-relay | 1 | 1 | 277 | 286 | 286 | 353 | 290 Status(Io(ConnectionReset)) | 4,138 | — | 4,138 | 3,795 |
| traced-standard-direct | 1 | 1 | 272 | 281 | — | 157 | — | 4,066 | — | — | 125 |
| traced-standard-direct | 2 | 1 | 298 | 309 | — | 188 | — | 4,459 | — | — | 122 |
| traced-standard-direct | 3 | 1 | 207 | 216 | — | 170 | — | 3,077 | — | — | 47 |
| traced-standard-relay | 1 | 1 | 248 | 258 | — | 150 | — | 3,713 | — | — | 109 |
| traced-standard-relay | 2 | 1 | 233 | 245 | — | 178 | — | 3,484 | — | — | 71 |
| traced-standard-relay | 3 | 1 | 252 | 266 | — | 205 | — | 3,773 | — | — | 61 |

In the two controlled baseline traces, the shaper destroyed the early socket and the poller classified the typed status error as a transport failure. Both failure counts remained zero. The eventual read was admitted one or two monotonic milliseconds after the preserved deadline.

Diagnostic phase columns through original admission use milliseconds from link cut. The last column starts at restoration. The exact original and actual admission times in the injected monotonic clock are recorded separately. The Rust trace timestamps are mapped into the fixture’s relative timeline using the shared worker wall clock. The interval from link restore to accepted TCP uses Node monotonic time throughout. Browser paint is the second consecutive visible frame. The reported historical 3.88-second gap has no matching scheduler and rejected-socket witness, so its exact cause remains unverified.

On both candidate scheduler traces the next admitted probe reached the restored link before the original deadline, after 679 ms on direct and 696 ms on forced relay. The pinned status succeeded on that probe. The candidate schedules up to five additional attempts after typed pinned-status transport failures. It uses a jittered 625 ms interval from the failed attempt’s completion. An extra attempt must fit before the original deadline and rechecks the current focused enrollment. The cap and the original deadline keep an offline peer on its ordinary backoff path.
All 94 peer-gateway library tests passed. The scheduler tests exercise the six-attempt bound during a sustained outage, expiry while pinned status is in flight, focus closure, preservation of the original deadline and ordinary backoff afterward. Clippy passed with warnings denied. [Scheduler tests](../../../../crates/nessa-peer-gateways/tests/poller.rs)

## Reproduction and interpretation

Use the archived runner on each recorded runtime revision from a checkout with the repository’s Node dependencies, installed Chromium and a disposable Linux Secret Service. Each receipt includes the exact invocation, fixture patch hash, executable SHA-256 and route checks. The archived `measured-source.bundle` makes the candidate commit available with `git bundle unbundle /path/to/measured-source.bundle` in a checkout that contains the baseline.

```sh
export CARGO_TARGET_DIR="$PWD/target"
CARGO_PROFILE_DEV_DEBUG=0 cargo build --locked --bin nessa
export MCP_LIVE_NESSA="$CARGO_TARGET_DIR/debug/nessa"
bash /path/to/run-reconnect.sh "$PWD" direct "$(git rev-parse HEAD)" /tmp/reconnect-direct /path/to/fixture-observation.patch
```

Repeat with relay. For the controlled fixture use `missed-probe-fixture.patch`. To reproduce the scheduler traces, apply the matching Rust trace patch before building and reverse it before running the JS fixture; use `run-reconnect-one.sh` for a single diagnostic burst. The original-workload diagnostic fixture collects the same events and omits the rejection wait.

| Cohort | Source revision | Executable SHA-256 | Browser | Fixture exit |
| --- | --- | --- | --- | ---: |
| 1940-baseline-direct | `5072008811a6a3426feee040b6f932cb0ab893a4` | `5b9bbd724c2608003c00fb30c4a4eee8ee1bbe25c3bce95e31869c6291b863ab` | 153.0.8010.12 | 1 |
| 1940-baseline-relay | `5072008811a6a3426feee040b6f932cb0ab893a4` | `5b9bbd724c2608003c00fb30c4a4eee8ee1bbe25c3bce95e31869c6291b863ab` | 153.0.8010.12 | 1 |
| 1940-candidate-direct | `9309b6d3f9c775090b8de84f9dbedd744dba2e38` | `f3754cf4cafbabc80bf18a3465c396be7b515d9c25645d1253ce63ec3a8f9419` | 153.0.8010.12 | 1 |
| 1940-candidate-relay | `9309b6d3f9c775090b8de84f9dbedd744dba2e38` | `f3754cf4cafbabc80bf18a3465c396be7b515d9c25645d1253ce63ec3a8f9419` | 153.0.8010.12 | 1 |
| 1940-missed-baseline-direct | `5072008811a6a3426feee040b6f932cb0ab893a4` | `5b9bbd724c2608003c00fb30c4a4eee8ee1bbe25c3bce95e31869c6291b863ab` | 153.0.8010.12 | 1 |
| 1940-missed-baseline-relay | `5072008811a6a3426feee040b6f932cb0ab893a4` | `5b9bbd724c2608003c00fb30c4a4eee8ee1bbe25c3bce95e31869c6291b863ab` | 153.0.8010.12 | 1 |
| 1940-missed-candidate-direct | `9309b6d3f9c775090b8de84f9dbedd744dba2e38` | `f3754cf4cafbabc80bf18a3465c396be7b515d9c25645d1253ce63ec3a8f9419` | 153.0.8010.12 | 1 |
| 1940-missed-candidate-relay | `9309b6d3f9c775090b8de84f9dbedd744dba2e38` | `f3754cf4cafbabc80bf18a3465c396be7b515d9c25645d1253ce63ec3a8f9419` | 153.0.8010.12 | 1 |
| traced-candidate-control-direct | `9309b6d3f9c775090b8de84f9dbedd744dba2e38` | `57dd6220d4ccb5fca09d46ddf68370bc7c1ab840923681a89c2e82da7574efb1` | 153.0.8010.12 | 1 |
| traced-candidate-control-relay | `9309b6d3f9c775090b8de84f9dbedd744dba2e38` | `57dd6220d4ccb5fca09d46ddf68370bc7c1ab840923681a89c2e82da7574efb1` | 153.0.8010.12 | 1 |
| traced-control-direct | `5072008811a6a3426feee040b6f932cb0ab893a4` | `a4f37dbfd2d4b29a4a31f0b072b5c548820edcf36dd1b0b5934bb2854370a806` | 153.0.8010.12 | 1 |
| traced-control-relay | `5072008811a6a3426feee040b6f932cb0ab893a4` | `a4f37dbfd2d4b29a4a31f0b072b5c548820edcf36dd1b0b5934bb2854370a806` | 153.0.8010.12 | 1 |
| traced-standard-direct | `5072008811a6a3426feee040b6f932cb0ab893a4` | `a4f37dbfd2d4b29a4a31f0b072b5c548820edcf36dd1b0b5934bb2854370a806` | 153.0.8010.12 | 1 |
| traced-standard-relay | `5072008811a6a3426feee040b6f932cb0ab893a4` | `a4f37dbfd2d4b29a4a31f0b072b5c548820edcf36dd1b0b5934bb2854370a806` | 153.0.8010.12 | 1 |

A fixture exit of 1 can accompany complete Product recovery because the runner requests LivePage evidence. Each row retains the actual carrier witnesses and the original raw exit.

[Sanitized raw reports and runners](raw-reports.tar.gz) · [Machine-readable measurements](measurements.json) · [Earlier post-connect measurements](../post-connect-1939/README.md)
