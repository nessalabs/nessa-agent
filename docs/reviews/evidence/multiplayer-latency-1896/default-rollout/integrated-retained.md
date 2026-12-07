# Default desktop delivery with the integrated grant scheduler

Two already-open production Chromium windows watched one chat. The sender clicked Send on a unique 256-byte message. The other window had to show that marker for two consecutive frames. The follower used its negotiated default on an enrolled connection. Each route carried 1,000 messages across 20 fresh sessions.

| Route | Visible by 5 s | Visible p50 ms | Visible p95 ms | Visible p99 ms | Within 500 ms | First SQLite observation p95 ms |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Direct | 1,000/1,000 | 344.9 | 472.6 | 674.1 | 966 | 182.2 |
| Forced relay | 1,000/1,000 | 337.7 | 448.0 | 572.6 | 980 | 177.8 |

Every message had a matching receiver SQLite record and a logged LivePage transaction covering that record’s position. No Product record requests preceded any of those 2,000 observations. The direct address refused connections at the start and end of every forced-relay session. All timed sends, including the slowest workers, are in the archive.

## Reading the timings

Send-to-visible starts at the capture-phase composer click and ends at the second qualifying animation frame in the receiving pane. Each browser clock is calibrated against the same Node monotonic clock. The archive includes summed clock uncertainty for each send, the origin acceptance event, sending pane local echo, covering transaction, and the first polling observation of peer SQLite. A polling observation can occur after the independently observed screen paint. The percentile of a difference is computed from paired observations for the same marker.

## Reproduction

Five independent Linux x86-64 cloud workers each had 4 CPUs and 12 GiB of memory. Each worker ran four fresh sessions of 50 sends on direct and then forced relay. The follower’s active connection was shaped to 100 ms RTT and 10 Mbit/s. Node 24 and the bundled Chromium browser ran the production desktop. The gateway executable came from `6eec0eabe5f14fadc9fca0b484c8c0ca4a6574a4` and its SHA-256 was `da2309d52e99c8de8c790866336c61faad601ba86bd713935c0b9c1688dd8ab7`. The benchmark source was the same checkout. The subsequent #1930 head `018fd4f49e51a39c031205b6a5089cfdfe2eb9de` changed tests, documentation and Rust comments.

```sh
cargo build --locked -p nessa-server --bin nessa
export MCP_LIVE_NESSA="$PWD/target/debug/nessa"
for transport in direct relay; do
  node verification/desktop/scripts/two-window-chat.mjs \
    --default-carrier --route retained --carrier live --transport "$transport" \
    --samples 200 --sessions 4 --binary-revision "$(git rev-parse HEAD)" \
    --output "$transport.json"
done
```

Start from the repository’s Linux browser and Secret Service prerequisites. Both desktop carrier environment overrides were omitted. Each shard retained its original exit status, including workers whose own p95 exceeded 500 ms. All 1,000 rows per route contribute to the pooled result. [Raw sessions and exit statuses](retained-final.tar.gz) · [Pooled and per-worker timing](retained-final.json) · [Earlier default-carrier control](matched-main.md) · [Pre-rollout desktop results](../live-delivery/README.md)
