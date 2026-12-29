# Headless Linux `nessa-server` Gateway

This guide covers running a full `nessa-server` gateway headlessly on a Linux
VM, devbox, or container with native Ghostty terminals (`--features nessa-server/terminals`),
non-interactive vault startup, and `wss://` reachability (ADR 1417, [#1418](https://github.com/nessalabs/nessa-agent/issues/1418)).

## 1. Build with terminals

Build the pinned `libghostty-vt` library and compile the `nessa` binary:

```bash
eval "$(scripts/terminal/ghostty.sh)"
cargo build --release --locked -p nessa-terminal-helper --features engine
cargo build --release --locked -p nessa-server --bin nessa --features nessa-server/terminals
```

Or build the container image from the repository root:

```bash
docker build -f docs/guides/headless-gateway/Dockerfile -t nessa-gateway-headless .
```

## 2. Configure `wss://` reachability (`config.json`)

Under `$NESSA_DATA_DIR/config.json` (`0600`, regular non-symlink file) when
`NESSA_STAGE=prod` (or `$NESSA_DATA_DIR/$NESSA_STAGE/config.json` for
non-`prod` stages), enable native pairing and a web tunnel (`cloudflared` quick
tunnel or a named Cloudflare tunnel):

```json
{
  "native": {
    "listenAddress": "127.0.0.1:0",
    "tunnel": {
      "provider": "cloudflare",
      "mode": "quick"
    }
  }
}
```

For a named Cloudflare tunnel with a stable hostname, set `"mode": "named"`,
`"hostname": "https://gateway.example.com"`, and place the tunnel token in
`$NESSA_DATA_DIR/tunnel/token` (`0600`; or `$NESSA_DATA_DIR/$NESSA_STAGE/tunnel/token`
for non-`prod` stages).

## 3. Optional headless vault unlock

Create a private passphrase file (`0600`, regular non-symlink file, meeting
Nessa's vault passphrase policy):

```bash
install -m 0600 /dev/null /etc/nessa/vault-passphrase
printf '%s\n' '<your-vault-passphrase>' > /etc/nessa/vault-passphrase
```

Start `nessa server` with `--vault-passphrase-file`:

```bash
NESSA_STAGE=prod NESSA_DATA_DIR=/var/lib/nessa \
  nessa server --provision-local --vault-passphrase-file /etc/nessa/vault-passphrase
```

- On first boot (`Unconfigured`), `nessa` initializes and unlocks the encrypted
  vault before binding listeners.
- On subsequent boots (`Locked`), `nessa` unlocks the existing vault.
- Any file, permission, symlink, policy, or wrong-passphrase error fails closed
  before listening.
- On shutdown, the headless vault session closes and wipes key material.

## 4. Verify health and pair a client

Check readiness:

```bash
curl -fsS http://127.0.0.1:18789/health
```

Read the tunnel reachability address and create a device pairing invitation:

```bash
NESSA_STAGE=prod NESSA_DATA_DIR=/var/lib/nessa nessa call gateway.getReach \
  --credential-file /var/lib/nessa/auth/surfaces/nessa-cli.token --params '{}'
NESSA_STAGE=prod NESSA_DATA_DIR=/var/lib/nessa nessa call pairings.create \
  --credential-file /var/lib/nessa/auth/surfaces/nessa-cli.token --params '{}'
```

Use the reported `wss://` tunnel address and pairing code to pair Phone or
Desktop. Native ⌘J shells and Run blocks run directly inside this VM via
in-process `pty-runtime` + Ghostty and keep running when clients disconnect.

## 5. Cloud Box

A Cloud Box is a VM that runs this gateway for one person, created from
the desktop app and managed in Settings › Devices. It is made from the same workspace image as any
other cloud VM: no image carries the gateway. The gateway that makes the box
installs its own release in it
([cloud-box-install.md](../../state/services/gateway/cloud-box-install.md)):

1. Before any VM is made, it reads `host-manifest.json` and its signature from
   its own release on GitHub, checks them with the app's updater key, and
   takes the `linux-x86_64` bundle's URL and sha256. A build that was never
   published (one built locally, say) installs the latest published release
   instead, checked the same way.
2. It puts the helper ([`nessa-gateway-bootstrap`](./nessa-gateway-bootstrap)),
   [`gateway.env`](./gateway.env) and [`install-cloud-box`](./install-cloud-box)
   in the VM's `~/.nessa-box/`.
3. `install-cloud-box` downloads the bundle, refuses bytes whose sha256
   differs, unpacks it beside any earlier tree and switches
   `~/.nessa-box/runtime` to it only once complete, and installs the pinned
   `cloudflared` (checked against `tunnel-releases.json`). The VM needs
   `curl`, `sha256sum`, `tar`, `zstd` and `setsid`, and runs it as its own
   user: nothing needs root.

Then the gateway runs `~/.nessa-box/bin/nessa-gateway-bootstrap` in the box:

| Command | Prints |
| --- | --- |
| `create` | Starts the gateway (`nessa server --provision-local`, with the runtime's agents) and an app tunnel, then `{"url":"wss://…","credential":"…"}`: the tunnel address Desktop connects to and the box's desktop credential |
| `status` | `{"url":"wss://…"}`, starting either process again if it ended and admitting work again on a gateway left drained |
| `drain` | `{"drained":true}` only when `gateway.drain` closed the gateway to new work because nothing ran; the box is stopped only after it |
| `reopen` | `{"reopened":true}` once a drained gateway admits work again, after a stop that did not happen |

Any failure from making the VM to the first `create` removes the VM. Every box
makes its own vault passphrase, owner token and desktop credential on its
first `create`.

### The box's address

On every create and wake, the gateway that made the box asks the cloud to
serve the box's gateway port (`NESSA_PORT` in `gateway.env`, 7420) at an
address of its own. Boat answers `https://<subdomain>-7420.on.boat.dev`, the
same one every time for that VM, served publicly with no Boat token in front:
the box's gateway authenticates every request itself, as it does through the
tunnel. That address is given to Desktop only after a WebSocket upgrade to its
`/connection` succeeds there and the first frame is the gateway's own session
challenge, and only when the address is a host under `.on.boat.dev` on the
default port: Desktop sends the box's credential wherever it points, so an
answer naming any other host is not used. Otherwise, and on a cloud with no address of its
own (Agent37 for now), Desktop gets the helper's quick tunnel address, which
changes each time the tunnel starts.

When a running box stops answering at its address, Desktop asks the gateway
that made it where the box runs now: the box is woken, which starts whatever
ended and answers its current address. A sleeping box stays asleep until
someone presses Wake. A box woken three times in a row without its gateway
answering is left for the Wake button too.

Two things to know about this address:

- It is predictable and lasts as long as the VM. Anyone who learns it can
  reach the box's gateway and try to sign in, exactly as at the tunnel
  address; the gateway's own pairing and credentials are the only lock.
- The box answers at both addresses: the helper still starts its quick
  tunnel on every start, even once the published address works. Taking the
  tunnel away, and unpublishing the port when the probe fails, is a
  follow-up.
