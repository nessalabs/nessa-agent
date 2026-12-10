# Agent install

Getting an agent's own pinned runtime onto this machine: choose the release
Nessa tested for this host, fetch it over HTTPS, check its digest, unpack it
into a private store, record what is installed, and reclaim what a newer pin
replaced.

```text
nessa-server ──▶ nessa-agent-install ──▶ nessa-local-storage
                                    └──▶ nessa-auth, nessa-protocol
```

Arrows are compile-time dependencies. nessa-server uses it as
`nessa_agent_install`, composes it (`composition/installed_launch.rs`). Nothing installs into the store any more;
the crate goes once the launch side reads installed CLIs (ADR 2109).

| Path | Responsibility |
| --- | --- |
| `src/domain/` | Pins, release contents, host platform, install attempts and reclamation rules. No disk or network. |
| `src/application/` | The install and reclamation flows, and the ports they drive (`ports.rs`). Nothing calls the install flow any more; it goes with the crate. |
| `src/infrastructure/` | Pinned releases compiled in from `data/agent-releases.json`, the managed runtime store, and the durable audit and delivery journals. HTTPS archives are `nessa-https-archives`. |
| `data/agent-releases.json` | The pins the managed store checks a launch against. |
| `tests/` | Unit tests, included with `#[path]`; `support.rs` is the shared fixtures, also built for nessa-server's tests under the `test-support` feature. |
