# Cell of gateway processes

## User intent

One cell serves several organizations. Each organization's gateway is the
same program a single-organization hosted deployment runs, as a process of
its own that the cell starts at the first request for the organization,
routes to by host, and stops when the control plane suspends or retires the
organization. One organization's crash, load or mistake stays in its own
process. (Saurav chose a process per organization over one process for all
on 2026-12-06: the gateway is built around one process, and the operating
system then keeps organizations apart.)

This feature is the runtime of the [cell host](cell-host.md): the child
process and its lifecycle, the front that routes a connection to it, the
per-deployment settings files, and the `nessa cell` commands. The admin API
over mutual TLS (`protocol/cell/v1.json`), the wake on tenancy changes, drain
of one replica and the router are later slices; until then an operator
writes rows with `nessa cell tenancy put` and the cell polls. The contract is
`docs/design/logical-gateway/enterprise-contracts.md` §1.7 and §2.9.

## Requirements

- **CELLCHILD-001**: A gateway process is started once, told to stop at most once and killed at most once; it is never signalled after it exited; it ends as failed (never healthy), lost (exited by itself while healthy) or stopped (asked to stop), and as exactly one of them.
  Required scenarios: every-order-of-signals-keeps-the-process-rules
- **CELLCHILD-002**: A deployment's gateway is handed to requests only after its `/health` answered 200. One that exits first, or is not healthy within the start time, is killed and its requests are refused `Unavailable`.
  Required scenarios: a-gateway-is-handed-out-once-it-is-healthy, a-gateway-that-never-gets-healthy-is-killed-and-refused, a-gateway-that-exits-before-it-is-healthy-is-refused, a-program-that-cannot-be-started-is-refused
- **CELLCHILD-003**: When the row leaves Serving the gateway is asked to stop (SIGTERM) and killed after the grace time; the slot is free only when the process has exited.
  Required scenarios: a-suspended-gateway-is-asked-to-stop-and-the-slot-waits-for-exit, org-suspend-resume-and-retire
- **CELLCHILD-004**: A gateway that exits by itself is seen by the host through `stopped`; the next request on a Serving row starts another.
  Required scenarios: a-gateway-that-exits-by-itself-is-replaced-on-the-next-request, two-org-isolation-and-process-replace
- **CELLCHILD-005**: Healthy means an HTTP 200 on `/health` within two seconds, and nothing else.
  Required scenarios: only-a-200-on-health-is-healthy
- **CELLCHILD-006**: The cell reaches a gateway only through the unix socket that gateway made in the directory of its own launch. The health answer that makes it ready and every forwarded byte go to that socket, so neither can reach another process, alive or started later.
  Required scenarios: a-gateway-is-handed-out-once-it-is-healthy, a-directory-with-two-sockets-names-no-gateway, a-gateway-that-is-gone-gets-no-bytes-and-the-request-is-unavailable
- **CELLFRONT-001**: The front reads one HTTP/1 request head of at most 32 KiB and takes the one Host it names; a head with no Host, two Hosts, an absolute target or another protocol, or a line ending that is not CR LF, is answered 400.
  Required scenarios: a-head-names-its-host-and-path, a-head-that-cannot-name-one-host-is-refused
- **CELLFRONT-002**: A host the cell does not serve is answered 421 with `Nessa-Placement-Epoch`; a deployment that cannot be reached now is answered 503 with `Retry-After`.
  Required scenarios: a-refusal-says-what-the-router-needs
- **CELLFRONT-003**: A request for a served host reaches that deployment's gateway byte for byte, and the bytes of the answer come back; `/health` on a host no deployment claims is the cell's own.
  Required scenarios: a-request-reaches-the-gateway-of-its-host-unchanged, a-host-the-cell-does-not-serve-is-misdirected-with-the-row-epoch
- **CELLLAUNCH-001**: A deployment's settings file is `NAME=value` lines. It may not name another deployment, the listen host or port, the socket directory, or one of the cell's own settings (the list `CELL_SETTINGS`); a gateway setting such as `NESSA_CELL_KMS_KEY_ID` is the file's to set.
  Required scenarios: a-settings-file-is-names-and-values, a-file-may-not-name-another-deployment-or-the-cells-settings
- **CELLLAUNCH-002**: A gateway is launched with the cell's environment that is not Nessa's, then its file, then what the cell sets: loopback, any free port (the cell never uses it) and `NESSA_SOCKET_DIR`.
  Required scenarios: a-launch-is-the-cells-environment-then-the-file-then-the-address
- **CELLLAUNCH-004**: Every launch gets a new directory under `NESSA_CELL_SOCKETS`, readable only by the cell's user, that no launch had before, also across restarts of the cell. A name therefore means one launch for ever.
  Required scenarios: every-launch-gets-a-private-directory-no-launch-had-before
- **CELLLAUNCH-003**: A host is routed to the one deployment whose file names it as `NESSA_PUBLIC_ORIGIN`; a host two files claim is routed to neither. The origin is read by the gateway's own `PublicOrigin`, so a value the gateway would refuse claims no host. The cell names a gateway setting, the health path and the origin only through their owners in `env` and `server`.
  Required scenarios: a-host-names-the-one-deployment-whose-file-claims-it
- **CELLSETTINGS-001**: A cell starts only with its id, its listen address, its settings directory, its sockets directory and exactly one tenancy store.
  Required scenarios: a-cell-names-its-id-listener-files-and-one-tenancy-store, a-cell-with-a-setting-missing-or-wrong-does-not-start
- **CELLSETTINGS-002**: A gateway inherits no `NESSA_` variable from the cell.
  Required scenarios: a-gateway-inherits-nothing-of-nessas-from-the-cell
- **CELLSETTINGS-003**: `nessa cell serve`, `tenancy list` and `tenancy put` parse; anything else prints the help.
  Required scenarios: cell-commands-parse-and-anything-else-prints-their-help
- **CELLSETTINGS-004**: `tenancy put` writes one row through `TenancyStore::put` and says why a row was not written.
  Required scenarios: tenancy-put-writes-one-row-and-says-why-it-did-not

## Plan

- [x] `lost` The host is told when a running runtime ended by itself (model `DeploymentHost`, step Lost) and can drain.
- [x] `child` The process lifecycle as a pure `step`, walked in every order of signals; `ChildFactory` and `ChildGateway` on the ports `Spawner`, `Probe` and `Launches`.
- [x] `front` Head reader, refusals and the byte-for-byte forward.
- [x] `launch` Settings files as `Launches` and `Hosts`; the process adapter and the health probe.
- [x] `command` `nessa cell serve|tenancy` and its settings.
- [x] `eval` Stories `verification/eval/enterprise/stories/cell-two-org-isolation.ts` and `verification/eval/enterprise/stories/cell-org-retire.ts` on a real cell with two gateway processes.
- [ ] `admin` The admin API server, the tenancy wake, per-replica drain, steps `twoOrgAgents` and `twoOrgTelemetry`.

## Verification

- `spec_cellchild_*` in `crates/nessa-gateway-host/src/cell/child.rs` (the walk of every order of signals, and the factory on a fake process with a paused clock) and `cell/infrastructure/probe.rs`.
- `spec_cellfront_*` in `cell/front.rs`, over real sockets.
- `spec_celllaunch_*` in `cell/launch.rs`; `spec_cellsettings_*` in `env/cell.rs`, `tests/cli/arguments.rs` and `nessa-server/src/composition/cell.rs`.
- Eval stories in `verification/eval/enterprise/stories/`: `cell-two-org-isolation.ts` starts a cell with two organizations, checks that each gateway starts at its first request, that each owner credential signs in at its own host and is refused 401 at the other, that an unknown host is answered 421, that a killed gateway is replaced while the other keeps its process, and that stopping the cell leaves no gateway process. `cell-org-retire.ts` suspends, resumes and retires one organization and checks the process, the 421 epoch and the other organization each time.

## Review decisions

- Round 1 (Codex, 2 findings). Both came from the cell re-deciding something that already had an owner.
  - The child factory reported an exit to the host through a callback, so the report could arrive before the host kept the runtime and was dropped. Structural fix: the host owns the watch (CELLHOST-004); `on_lost` and the public `lost` are gone, and a request whose gateway ended before it was handed over is refused instead of starting more.
  - `launch.rs` read `NESSA_PUBLIC_ORIGIN` with its own parser that disagreed with the gateway's. Structural fix: the cell names no gateway fact itself. The origin goes through `PublicOrigin`, setting names come from `env`, the health path from `server::entrypoint::origin` (CELLLAUNCH-003).
- Round 2 (Codex, 1 finding). A settings file could not carry `NESSA_CELL_KMS_KEY_ID`, which the gateway needs, because the cell refused every name starting `NESSA_CELL_`. Same cause as round 1 in another form: a name pattern guessed at a set that has an owner. The cell's own settings are now the list `CELL_SETTINGS` in `env/cell.rs`, and only those are refused in a file.
- Round 3 (Codex, 1 finding; third round, so the structure was re-evaluated instead of patched). A request admitted to a gateway that then exited could be forwarded to whatever process got that loopback port next. The local review had already found the same shape once (two starting gateways given one port) and patched it with a set of held ports. Diagnosis: a loopback port is a name the cell does not own. The kernel hands it to anyone, and it means different processes over time, so every use needed its own guard. Structural change: the cell no longer addresses a gateway by port. Each launch gets a private directory that is never used again and the gateway serves its existing unix socket there (the one `nessa-ssh-forward` already uses). The held-port set, the port picking and its retry are gone (CELLCHILD-006, CELLLAUNCH-004).
