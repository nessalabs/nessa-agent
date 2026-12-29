# Returning to the paired gateway

A phone that moves off the local network keeps its enrollment. When the local
network returns, it can use the gateway directly again.

## Rules and evidence

- [test] After a silent loss of an idle direct path with a configured relay,
  the local client completes both authenticated relay reads in less than three
  seconds, with or without a path notification. Check
  `paired_product_route_recovery_silent_loss` and
  `paired_product_route_recovery_path_change`.
- [test] An active phone observes changes after the initial path sample.
  A change asks the current gateway for a response and advances the next
  pinned direct check. An answer keeps the live link. Check
  `paired_product_route_recovery_path_change` and `linkedPathChangesIgnoreInitialAndDuplicateSamples`.
- [test] A repeated hint cannot postpone a heartbeat deadline. Preserve
  allowance for slow uploads and suspended clocks. Check `fast_direct_heartbeat`.
- [test] If direct accepts TCP but never answers TLS, try the configured
  remote route within the same opening deadline before sending a selector.
  Check `paired_product_route_recovery_stalled_tls`.

- [test] Two direct checks slower than the direct handshake limit must
  leave the relay usable. Check `paired_product_route_recovery_slow_probe`.
- [test] Losing a live direct socket ends that physical session. The app reopens
  with the same addresses and credential. The configured relay carries both
  directions of the authenticated conversation reads. Check `paired_product_route_recovery`.
- [test] A remote connection with a saved direct address checks it with pinned
  TLS. A malformed handshake leaves the remote session usable.
  Check `paired_product_route_recovery_invalid_tls`.
- [test] Stale evidence, contention and a probe callback failure do not retire
  the live route. Check `direct_probe_expires_before_a_suspended_worker_can_switch`
  and `probe_callback_panic_is_an_isolated_io_failure`.
- [test] Only a verified direct path and an idle request queue permit a voluntary
  return to direct. The next ordinary dial prefers direct. No command is replayed by the
  physical worker. Check `paired_product_route_recovery` and `direct_return_requires_idle_calls`.

The probe uses one bounded socket and one worker per remote session at most.
Each poll takes O(1) extra work and space. The app owns reconnecting and
reestablishing subscriptions. A connection without a direct address cannot probe.

## Local evaluation

Run the [two-process checks](../../../docs/design/auth/tunnel.md#recovering-a-live-connection).
The development build at `49823537b` ran each scenario five times on one Mac.
The harness reopens immediately after draining. It measures from loss or
restoration until both authenticated catalogue calls return the expected
conversation IDs, with traffic observed in both directions on the chosen route.

| Scenario | Median time to both reads | Observed range |
| --- | ---: | ---: |
| Silent loss without a path change | 1,840 ms | 1,839–1,861 ms |
| Silent loss with a path change | 1,331 ms | 1,330–1,340 ms |
| Silent loss and stalled direct TLS on reopen | 2,340 ms | 2,338–2,353 ms |
| Direct restored with a path change | 426 ms | 319–431 ms |
| Direct restored without a path change | 5,169 ms | 5,168–5,177 ms |

The previous harness at `b8bee475b` measured 35,636 ms for one silent loss
with the standard heartbeat. The shorter idle interval on paired direct
connections can send about 100 `connection.get` calls per minute when the
gateway answers immediately. These checks measure neither battery use nor
the app's retry wait, mobile scheduling and WAN latency. A busy session
can delay a return to direct. Without a path change, the next check can
be up to 60 seconds away after repeated failures.

## What other systems test

- [iroh Patchbay](https://github.com/n0-computer/iroh/blob/8c8b4be4f95fda1309dbd78e74f050322cac2b6f/iroh/tests/patchbay.rs#L193-L337)
  changes NAT conditions and requires a return to direct within 15 seconds.
  That is a test timeout. The Nessa samples fall inside that time on loopback.
  Patchbay also checks traffic over the same logical connection after a
  five-second outage. Nessa opens a new authenticated session.
- [Tailscale](https://tailscale.com/kb/1257/connection-types) can start on a
  relay and upgrade to direct. Its [path selection](https://github.com/tailscale/tailscale/blob/b3c6c81757947c70eb17104a2c5403dfbf3580a5/wgengine/magicsock/endpoint.go#L627-L651)
  can send encrypted packets on both routes while confidence in a path changes.
  Nessa prefers direct at dial time and has one active product channel.
- [QUIC path validation](https://www.rfc-editor.org/rfc/rfc9000#section-8.2.4)
  keeps a working path usable when validation fails. The
  [QUIC interoperability runner](https://github.com/quic-interop/quic-interop-runner/blob/1458e18e271c55dae8acc972ee54714296b60c8f/testcases_quic.py#L1168-L1245)
  checks transfer continuity during migration. Nessa's failed-probe case
  verifies further relay reads. A continuous transfer, missed subscription
  events and duplicate command effects across a migration remain unmeasured.

These are comparisons of test coverage. The external suites were not run.
