# Retained follow scheduling evidence

Three isolated Modal Linux workers used the same four-CPU allocation, the same image, Chromium 153.0.8010.12, and the same gateway executable. The runner shaped the enrolled follower’s direct native link to 100 ms RTT and 10 Mbit/s. Both carrier configuration values were omitted. The fixture selected the last ranked chat, verified its direct LivePage receipt against the exact durable SQLite stream, and recorded action-to-visible paint.

The integrated test commit was `b0b19a5725137acae00a8715ce146368729880e5`. The executable SHA-256 was `d0074498a3b053df457dd63b0e96c5808c75f8a7705c202690843ab7d424cb48`. This tested the copy change with the enrolled peer Product view support reviewed separately for #1923. Raw browser, wire and durable receipts are in [cases.json.gz](cases.json.gz).

| Followed chats | Foreground rank | Painted by 5 s | Painted by 500 ms | Paint p95 | Relative to one | Unrelated Product views acknowledged | Peak proxy socket-half pairs (rounded up) |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 1 | 24/24 | 24/24 | 401.1 ms | 1.00× | 0 | 3 |
| 8 | 8 | 24/24 | 24/24 | 368.7 ms | 0.92× | 5 | 9 |
| 9 | 9 | 24/24 | 24/24 | 402.0 ms | 1.00× | 5 | 9 |

| Followed chats | Foreground sends overlapping submissions | Background turns submitted | Last background marker durable after final submit | Unrelated overflow durable | Grant withdrawal observed | Unrelated marker durable after withdrawal |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 8 | 24/24 | 64 | 20.94 s | 281.3 ms | 385.0 ms | 893.2 ms |
| 9 | 24/24 | 64 | 30.52 s | 532.9 ms | 387.3 ms | 894.4 ms |

| Followed chats | Click to origin acceptance p95 | Click to covering LivePage commit p95 | Click to SQLite observation p95 | Foreground Product reads before apply |
| ---: | ---: | ---: | ---: | ---: |
| 1 | 41.1 ms | 123.5 ms | 142.2 ms | 0 |
| 8 | 38.7 ms | 154.4 ms | 174.0 ms | 0 |
| 9 | 36.4 ms | 144.5 ms | 158.4 ms | 0 |

These observations bound where the visible delay occurs. The runner does not separately timestamp the decoded page’s arrival in the grant writer’s mailbox.

Both multi-chat sessions held eight shaped connections after warmup. Separate socket lifecycle runs with the same executable classified TCP accepts, established pairs, FIN and each side’s close by stage. Each run had one brief overlap with a ninth established pair during backlog catch-up, about 24.5 seconds after warm qualification. The origin sent FIN on that extra connection after about 270 ms. The eight existing pairs stayed open. At withdrawal, the proxy saw eight established pairs before the revoked view closed. The socket-half column is the original proxy measure, rounded up, and includes incomplete or retiring pairs.

The origin tracing repeat matched that connection to the native `OpenDiscovery` operation using the proxy’s upstream ephemeral port. The Product permit count was eight when discovery started and when it finished. Discovery used the separate ingress pool. The extra TCP pair therefore carried discovery while the Product pool remained at eight. The scheduler’s capacity-transition regression counts the pending Product open and retires two quiet views before reserving both selected-path sockets.

The background workload submits 64 unrelated turns of 6 KiB each into an already retained transcript. The overflow marker is a different chat from the foreground selection. The withdrawal receipt requires the exact chat to disappear from both the retained grant and progress lookup and the follower’s conversation list. The later unrelated marker proves continued copy after that fence.

The one-chat quiet window lasted 30.00 s with an accepted and armed LivePage, 0.75 follower CPU-seconds and 6,090 shaped bytes. The first subsequent paint took 421.3 ms. The raw quiet receipt covers both socket occupancy and scoped carrier activity.

## Reproduction

On Linux, build the gateway from this branch with `cargo build --locked -p nessa-server --bin nessa`. The desktop gateway includes the joined record feature through its peer gateway dependency. The benchmarked commit and this branch have the same Rust and desktop verifier sources. Set `MCP_LIVE_NESSA` to that executable and `build_revision` to its Git commit. The carrier argument specifies which witnessed path the runner qualifies. The default carrier option omits both startup overrides.

```sh
node verification/desktop/scripts/two-window-chat.mjs \
  --route retained --carrier live --transport direct --default-carrier \
  --samples 24 --sessions 1 --retained-chats 1 --idle-ms 30000 \
  --binary-revision "$build_revision" --output retained-1.json

for count in 8 9; do
  node verification/desktop/scripts/two-window-chat.mjs \
    --route retained --carrier live --transport direct --default-carrier \
    --samples 24 --sessions 1 --retained-chats "$count" --background-notes 64 \
    --binary-revision "$build_revision" --output "retained-$count.json"
done
```

For the diagnostic reruns, the raw archive contains the fixture-only patch in `socketObserverPatch` and the operation/permit tracing patch in `socketCreditObserverPatch`. Extract the corresponding patch from the archive, for example with `gzip -dc cases.json.gz | jq -r .socketCreditObserverPatch` and apply it from this branch before repeating a multi-chat profile with four sends. The production acceptance table above uses the unmodified executable.

## Earlier rehearsals

The warm eight-send exploratory run used `df34d5be`. At nine follows its slowest paint was 494 ms. Origin acceptance was observed at 104 ms, its covering LivePage commit at 206 ms and durable application at 214 ms. The remaining 280 ms was between durable observation and browser paint. Its observed TCP peak was nine before the two-reservation transition fix.

The cold selected rehearsal on `207958aa` retained the separate Product subscription refusal witness. Paint p95 was 350 ms, 353 ms and 362 ms at one, eight and nine follows. All 64 background turns became durable in each multi-chat run. The earlier and final profiles exercise different admission states.

The new-grant bootstrap path and the deferred page path are separate. The former copies a newly granted transcript under its current grant cursor and can replay the addition after an incomplete copy. The jobs above add records to a transcript the follower already holds.
