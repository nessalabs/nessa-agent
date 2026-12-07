# Focused shared chat catch-up after connecting, issue #1939

Median catch-up after TCP fell from 2,854 to 1,660 ms on direct and from 2,884 to 1,888 ms on forced relay. Both final routes recovered all three bursts through Product.

## Matched two-window runs

The baseline includes the earlier reconnect scheduler change from PR #1937. The baseline and candidate each ran three independent sessions on direct and forced-relay routes. Each session committed three distinct messages while the follower link was down. The fixture verified that the same visible Chromium window showed each marker once after restoration. The follower-facing link used 100 ms RTT and 10 Mbit/s per TCP connection. Forced relay verified TCP refusal at the saved direct endpoint.

| Revision and route | Complete bursts | Records committed / durable / planned | Carrier by actual witness | Restore to last paint, ms | First TCP to last paint, ms | Post-TCP median, ms |
| --- | ---: | ---: | --- | --- | --- | ---: |
| baseline-direct | 3/3 | 9/9/9 | Product 9 | 3,038 / 2,955 / 2,801 | 2,858 / 2,854 / 2,660 | 2,854 |
| baseline-relay | 3/3 | 9/9/9 | Product 9 | 3,205 / 5,741 / 2,998 | 3,126 / 2,878 / 2,884 | 2,884 |
| corrected-direct | 3/3 | 9/9/9 | Product 9 | 1,779 / 1,759 / 1,779 | 1,660 / 1,667 / 1,647 | 1,660 |
| corrected-relay | 3/3 | 9/9/9 | Product 9 | 1,993 / 2,042 / 1,997 | 1,896 / 1,862 / 1,888 | 1,888 |

The focused catch-up first uses the existing authenticated Product connection and its previously held exact-scope grant. Each page still presents the durable cursor, uses the current gateway authorization, and commits through the existing retained cache owner. The first catalogue scope and head checks still precede catch-up. The catalogue walk and grant subscription follow it.
If the focused read receives a scoped record refusal while the Product session remains usable, the final candidate continues the catalogue refresh on that session.
[Baseline catalogue-first path](https://github.com/nessalabs/nessa-agent/blob/05daa5f50466e5075584662660ca7adbb3a15fd6/crates/nessa-client-core/src/retained.rs#L2432-L2555) · [Focused catch-up](../../../../crates/nessa-client-core/src/retained/carrier/grant_backfill.rs)

The second clean baseline relay burst reached its first accepted socket 2,863 ms after restoration, consistent with the original retry retained by PR #1937. The fixture did not observe rejected sockets during that outage. This burst stays in the restore-relative totals. Each production timing row contains three sessions, so the report gives per-burst values and medians.

## Clean session receipts

| Revision and route | Session | All observed TCP accepts after restore, ms | Last paint after first TCP, ms | Last paint after restore, ms | SQLite observations by marker count |
| --- | ---: | --- | ---: | ---: | ---: |
| baseline-direct | 1 | 179 / 402 | 2,858 | 3,038 | 3/3 |
| baseline-direct | 2 | 100 / 320 | 2,854 | 2,955 | 3/3 |
| baseline-direct | 3 | 140 / 360 | 2,660 | 2,801 | 3/3 |
| baseline-relay | 1 | 79 / 426 / 3,166 | 3,126 | 3,205 | 3/3 |
| baseline-relay | 2 | 2,863 / 3,207 | 2,878 | 5,741 | 3/3 |
| baseline-relay | 3 | 114 / 456 | 2,884 | 2,998 | 3/3 |
| corrected-direct | 1 | 119 / 340 | 1,660 | 1,779 | 3/3 |
| corrected-direct | 2 | 92 / 314 | 1,667 | 1,759 | 3/3 |
| corrected-direct | 3 | 131 / 354 | 1,647 | 1,779 | 3/3 |
| corrected-relay | 1 | 97 / 435 | 1,896 | 1,993 | 3/3 |
| corrected-relay | 2 | 180 / 517 | 1,862 | 2,042 | 3/3 |
| corrected-relay | 3 | 109 / 446 | 1,888 | 1,997 | 3/3 |

## Earlier candidate timing

The earlier candidates used the same successful catch-up ordering. Their clean timings and the application probes below remain independently identified by source and executable digest.

| Route | Restore to last paint, ms | First TCP to last paint, ms | Carrier by actual witness |
| --- | --- | --- | --- |
| candidate-direct | 1,880 / 1,877 / 1,810 | 1,703 / 1,702 / 1,720 | Product 9 |
| candidate-relay | 1,800 / 1,966 / 2,085 | 1,696 / 1,921 / 1,930 | Product 9 |
| final-direct | 1,600 / 1,834 / 1,578 | 1,431 / 1,694 / 1,451 | Product 9 |
| final-relay | 2,036 / 1,995 / 1,996 | 1,910 / 1,881 / 1,860 | Product 9 |

## Application trace

The application probes were enabled in separate diagnostic builds. Values below are milliseconds after the first accepted TCP. The exact marker positions, authenticated Product requests, SQLite observations and Chromium paint stamps are in the raw receipts.

| Diagnostic route | Session | Pinned status complete | Catalogue Product ready | First catalogue head ready | Focused catch-up starts | Catalogue record walk starts | First record Head / Page | First durable commit | Last marker covered by durable commit | Last marker paint |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| traced-baseline-direct | 1 | 219 | 549 | 656 | — | 1,516 | 1,568 / 2,011 | 2,081 | 2,771 | 2,864 |
| traced-baseline-direct | 2 | 215 | 539 | 645 | — | 1,508 | 1,560 / 2,005 | 2,074 | 2,761 | 2,848 |
| traced-baseline-direct | 3 | 215 | 537 | 643 | — | 1,502 | 1,555 / 1,996 | 2,065 | 2,758 | 2,852 |
| traced-baseline-relay | 1 | 325 | 759 | 866 | — | 1,729 | 1,781 / 2,226 | 2,297 | 2,998 | 3,130 |
| traced-baseline-relay | 2 | 324 | 759 | 868 | — | 1,731 | 1,783 / 2,225 | 2,297 | 2,993 | 3,124 |
| traced-baseline-relay | 3 | 329 | 766 | 873 | — | 1,742 | 1,793 / 2,241 | 2,318 | 4,623 | 4,698 |
| traced-candidate-direct | 1 | 215 | 538 | 645 | 645 | — | 697 / 811 | 882 | 1,575 | 1,669 |
| traced-candidate-direct | 2 | 215 | 540 | 646 | 647 | — | 699 / 814 | 884 | 1,578 | 1,673 |
| traced-candidate-direct | 3 | 215 | 540 | 648 | 649 | — | 700 / 813 | 885 | 1,576 | 1,662 |
| traced-candidate-relay | 1 | 330 | 772 | 880 | 880 | — | 933 / 1,046 | 1,118 | 1,819 | 1,897 |
| traced-candidate-relay | 2 | 326 | 762 | 869 | 869 | — | 921 / 1,036 | 1,109 | 1,805 | 1,912 |
| traced-candidate-relay | 3 | 326 | 762 | 868 | 868 | — | 920 / 1,033 | 1,107 | 1,800 | 1,935 |
| independent-trace-direct | 1 | 221 | 549 | 656 | — | 1,517 | 1,569 / 2,013 | 2,082 | 2,775 | 2,893 |
| catalogue-calls-direct | 1 | 223 | 550 | 658 | — | 1,523 | 1,575 / 2,016 | 2,088 | 2,792 | 2,874 |

| Diagnostic route | Session | First commit work | Last covering commit work | Head / Page before last covering commit | Grant connection start after first TCP, ms |
| --- | ---: | --- | --- | --- | ---: |
| traced-baseline-direct | 1 | the catalogue transcript walk | the catalogue transcript walk | 7 / 4 | — |
| traced-baseline-direct | 2 | the catalogue transcript walk | the catalogue transcript walk | 7 / 4 | — |
| traced-baseline-direct | 3 | the catalogue transcript walk | the catalogue transcript walk | 7 / 4 | — |
| traced-baseline-relay | 1 | the catalogue transcript walk | the catalogue transcript walk | 7 / 4 | — |
| traced-baseline-relay | 2 | the catalogue transcript walk | the catalogue transcript walk | 7 / 4 | — |
| traced-baseline-relay | 3 | the catalogue transcript walk | the catalogue transcript walk | 11 / 5 | 2,951 |
| traced-candidate-direct | 1 | the focused transcript catch-up before the catalogue walk | the focused transcript catch-up before the catalogue walk | 4 / 4 | — |
| traced-candidate-direct | 2 | the focused transcript catch-up before the catalogue walk | the focused transcript catch-up before the catalogue walk | 4 / 4 | — |
| traced-candidate-direct | 3 | the focused transcript catch-up before the catalogue walk | the focused transcript catch-up before the catalogue walk | 4 / 4 | — |
| traced-candidate-relay | 1 | the focused transcript catch-up before the catalogue walk | the focused transcript catch-up before the catalogue walk | 4 / 4 | — |
| traced-candidate-relay | 2 | the focused transcript catch-up before the catalogue walk | the focused transcript catch-up before the catalogue walk | 4 / 4 | — |
| traced-candidate-relay | 3 | the focused transcript catch-up before the catalogue walk | the focused transcript catch-up before the catalogue walk | 4 / 4 | — |
| independent-trace-direct | 1 | the catalogue transcript walk | the catalogue transcript walk | 7 / 4 | — |
| catalogue-calls-direct | 1 | the catalogue transcript walk | the catalogue transcript walk | 7 / 4 | — |

The earlier candidate reached its first record Head 52–53 ms after the first catalogue Head returned. The baseline took 912–920 ms over the same boundary in its six traced sessions. Four focused Head and Page pairs reached the final marker before the catalogue transcript walk or a new grant subscription in every traced candidate session.

## Phase durations

| Diagnostic route | Session | First TCP to status | Status to Product ready | Product ready to first catalogue head | First catalogue head to first record head | First record head to last covering commit | Last covering commit to paint |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| traced-baseline-direct | 1 | 219 | 329 | 108 | 912 | 1,203 | 93 |
| traced-baseline-direct | 2 | 215 | 324 | 107 | 914 | 1,201 | 87 |
| traced-baseline-direct | 3 | 215 | 322 | 105 | 912 | 1,203 | 94 |
| traced-baseline-relay | 1 | 325 | 433 | 107 | 915 | 1,218 | 131 |
| traced-baseline-relay | 2 | 324 | 436 | 108 | 916 | 1,209 | 131 |
| traced-baseline-relay | 3 | 329 | 437 | 108 | 920 | 2,830 | 75 |
| traced-candidate-direct | 1 | 215 | 322 | 108 | 52 | 878 | 94 |
| traced-candidate-direct | 2 | 215 | 325 | 106 | 52 | 879 | 95 |
| traced-candidate-direct | 3 | 215 | 326 | 108 | 52 | 876 | 85 |
| traced-candidate-relay | 1 | 330 | 442 | 108 | 53 | 886 | 78 |
| traced-candidate-relay | 2 | 326 | 435 | 107 | 52 | 884 | 106 |
| traced-candidate-relay | 3 | 326 | 436 | 106 | 52 | 880 | 135 |
| independent-trace-direct | 1 | 221 | 328 | 108 | 913 | 1,206 | 118 |
| catalogue-calls-direct | 1 | 223 | 327 | 108 | 918 | 1,216 | 82 |

## Catalogue calls in the separate direct diagnostic

The initial authenticated catalogue Head returned before the rest of the metadata walk. Six more Head requests, one Manifest and one Resolve then preceded the first transcript read. This measured metadata interval took 865 ms, with the calls waiting about one shaped round trip each.

| Order | Product request | Start after first TCP, ms | Reply wait, ms |
| ---: | --- | ---: | ---: |
| 1 | conversation.catalogueHead | 550 | 107 |
| 2 | conversation.catalogueHead | 658 | 107 |
| 3 | conversation.catalogueHead | 765 | 108 |
| 4 | conversation.catalogueHead | 873 | 107 |
| 5 | conversation.catalogueHead | 981 | 106 |
| 6 | conversation.catalogueManifest | 1,088 | 108 |
| 7 | conversation.catalogueHead | 1,196 | 108 |
| 8 | conversation.catalogueResolve | 1,304 | 110 |
| 9 | conversation.catalogueHead | 1,414 | 107 |

A dash indicates a phase was outside the observation window or absent on that path. It does not establish that the phase never ran. Origin dispatch is logged before per-record policy admission. The ready socket and each successful record reply establish the authorized read path.

## Warm delivery after reconnect

One fresh session per listed revision and route recovered an offline burst, waited up to ten seconds for catalogue completion and a fresh grant LivePage acceptance with an armed read, then sent one new marker with the composer. The check requires one visible copy and a durable apply with a covering LivePage commit and no Product record request before the observation.

| Revision and route | Restore to first TCP, ms | Catalogue / grant ready after restore, ms | First TCP to fresh LivePage arm, ms | Readiness wait after offline observation, ms | SQLite / paint after click, ms | Visible copies | Actual carrier | Check |
| --- | ---: | --- | ---: | ---: | --- | ---: | --- | --- |
| baseline-direct | 113 | 3,090 / 4,307 | 5,648 | 2,765 | 133 / 275 | 1 | LivePage | passed |
| baseline-relay | 158 | 3,354 / 3,886 | 6,994 | 4,021 | 117 / 215 | 1 | LivePage | passed |
| earlier candidate direct | 2,651 | 5,407 / 5,834 | 4,639 | 3,264 | 125 / 198 | 1 | LivePage | passed |
| earlier candidate relay | 84 | 4,578 / 5,114 | 6,714 | 5,028 | 129 / 216 | 1 | LivePage | passed |

The same shape applies to these controls, with one burst per row. Arm timing uses the first retained LivePage arm after the first post-restore acceptance. The starting TCP time stays in the table because waiting for the original retry can extend a restore-relative result. The phase timing report keeps this separate from the clean three-session comparison.

## Reproduction and clock boundaries

The receipts preserve the full revision, binary SHA-256, source tree, Chromium version, command, exit code and observation overlays. Exit 1 can accompany a complete Product recovery because the original fixture requested LivePage witness evidence. Both complete delivery and the actual carrier are counted independently.

| Cohort | Runtime source | Executable SHA-256 | Chromium | Fixture exit |
| --- | --- | --- | --- | ---: |
| baseline-direct | `05daa5f50466e5075584662660ca7adbb3a15fd6` | `0486e288d32c32b974655f703ac0b80fbffaf431794df1a18b0db864bee6f06e` | 153.0.8010.12 | 1 |
| baseline-relay | `05daa5f50466e5075584662660ca7adbb3a15fd6` | `0486e288d32c32b974655f703ac0b80fbffaf431794df1a18b0db864bee6f06e` | 153.0.8010.12 | 1 |
| corrected-direct | `47a3ed71bb59efceca06c39ec5d79801a98ca9c2` | `2f9da7bee37ce95a35027ccb945602261301d881d26d3cfa74d1f3319461a291` | 153.0.8010.12 | 1 |
| corrected-relay | `47a3ed71bb59efceca06c39ec5d79801a98ca9c2` | `2f9da7bee37ce95a35027ccb945602261301d881d26d3cfa74d1f3319461a291` | 153.0.8010.12 | 1 |
| final-direct | `2532abac1029039f5e1eff0fee58792c81cdf697` | `86682d2dcc8f3c384c90f369d1a97c218d5345f749292fb9d09b952af5842520` | 153.0.8010.12 | 1 |
| final-relay | `2532abac1029039f5e1eff0fee58792c81cdf697` | `86682d2dcc8f3c384c90f369d1a97c218d5345f749292fb9d09b952af5842520` | 153.0.8010.12 | 1 |
| candidate-direct | `d8316a6944553d8952e6e40bf751ab898a585320` | `a412e672dc172d709dc6daab156c0b90525fab01aa922f36f2e83995596c6721` | 153.0.8010.12 | 1 |
| candidate-relay | `d8316a6944553d8952e6e40bf751ab898a585320` | `a412e672dc172d709dc6daab156c0b90525fab01aa922f36f2e83995596c6721` | 153.0.8010.12 | 1 |
| traced-baseline-direct | `05daa5f50466e5075584662660ca7adbb3a15fd6` | `d76773824912d993bb0e5f92d6f71c98e06c70b1b9af0e4718f54d07c2f043c2` | 153.0.8010.12 | 1 |
| traced-baseline-relay | `05daa5f50466e5075584662660ca7adbb3a15fd6` | `d76773824912d993bb0e5f92d6f71c98e06c70b1b9af0e4718f54d07c2f043c2` | 153.0.8010.12 | 1 |
| traced-candidate-direct | `d8316a6944553d8952e6e40bf751ab898a585320` | `b586969fe709d3f5794baed3a3574e9b443ae6dee476f0dbd5c56349275483a2` | 153.0.8010.12 | 1 |
| traced-candidate-relay | `d8316a6944553d8952e6e40bf751ab898a585320` | `b586969fe709d3f5794baed3a3574e9b443ae6dee476f0dbd5c56349275483a2` | 153.0.8010.12 | 1 |
| independent-trace-direct | `05daa5f50466e5075584662660ca7adbb3a15fd6` | `d76773824912d993bb0e5f92d6f71c98e06c70b1b9af0e4718f54d07c2f043c2` | 153.0.8010.12 | 1 |
| catalogue-calls-direct | `05daa5f50466e5075584662660ca7adbb3a15fd6` | `23e7aa826c63c172478ae3df17064390ad98d23ed06f3b602433a980da9ebbc6` | 153.0.8010.12 | 1 |
| continuity-baseline-direct | `05daa5f50466e5075584662660ca7adbb3a15fd6` | `d76773824912d993bb0e5f92d6f71c98e06c70b1b9af0e4718f54d07c2f043c2` | 153.0.8010.12 | 1 |
| continuity-baseline-relay | `05daa5f50466e5075584662660ca7adbb3a15fd6` | `d76773824912d993bb0e5f92d6f71c98e06c70b1b9af0e4718f54d07c2f043c2` | 153.0.8010.12 | 1 |
| continuity-direct | `d8316a6944553d8952e6e40bf751ab898a585320` | `b586969fe709d3f5794baed3a3574e9b443ae6dee476f0dbd5c56349275483a2` | 153.0.8010.12 | 1 |
| continuity-relay | `d8316a6944553d8952e6e40bf751ab898a585320` | `b586969fe709d3f5794baed3a3574e9b443ae6dee476f0dbd5c56349275483a2` | 153.0.8010.12 | 1 |

Link restoration and socket acceptance use the fixture’s Node monotonic clock. Browser paints are aligned using the fastest measured browser round trip and confirmed on two consecutive visible frames. The diagnostic Rust messages use the shared worker wall clock, mapped from the Node time origin. The timestamp after the SQLite commit is separate from the read-only SQLite probe’s first observation. The probe polls alongside browser checks, so its observation is an upper bound on when the marker committed.

The archived `measured-source.bundle` contains the three measured candidate commits. In a checkout that contains the baseline, `git bundle unbundle ~/path/measured-source.bundle` makes those exact commits available even if the development branch moves.

On a fresh checkout with Node dependencies, Chromium and Secret Service, extract the archive and set `EVIDENCE_ROOT` to its contents. Run the following at each recorded source revision.

```sh
export CARGO_TARGET_DIR="$PWD/target"
CARGO_PROFILE_DEV_DEBUG=0 cargo build --locked --bin nessa
export MCP_LIVE_NESSA="$CARGO_TARGET_DIR/debug/nessa"
for route in direct relay; do
  bash "$EVIDENCE_ROOT/run-reconnect.sh" "$PWD" "$route" "$(git rev-parse HEAD)" "/tmp/post-connect-clean-$route" "$EVIDENCE_ROOT/fixture-observation.patch"
done
```

For diagnostic runs, use the same checkout with `run-traced-reconnect.sh`. Pass `app-observation.patch` on the baseline or `candidate-app-observation.patch` on the candidate, followed by `phase-fixture-observation.patch` and `run-reconnect.sh`. The catalogue-call diagnostic uses `catalogue-observation.patch` with `run-reconnect-one.sh` on the baseline. The continuity check uses the candidate diagnostic binary with `run-continuity-reconnect.sh` and `continuity-fixture-observation.patch`.

[Earlier reconnect timing evidence](../focused-reconnect-1936/README.md) · [Peer reading design](../../../design/auth/peer-gateways.md#reading-a-peer)

[Sanitized raw reports and reproduction](raw-reports.tar.gz) · [Machine-readable measurements](measurements.json)
