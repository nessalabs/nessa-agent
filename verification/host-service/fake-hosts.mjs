// Hosts for `nessa host` checks: each alias is a HOME of its own on this
// machine, reached through fake-ssh.mjs, with fake-systemctl.mjs as its
// systemd; and bundles made from a real `nessa`.
import { spawnSync } from "node:child_process"
import { chmodSync, copyFileSync, mkdirSync, readFileSync, writeFileSync } from "node:fs"
import { dirname, join, resolve } from "node:path"
import { fileURLToPath } from "node:url"
import { zstdCompressSync } from "node:zlib"

const here = dirname(fileURLToPath(import.meta.url))
const root = resolve(here, "../..")

/** Programs and host homes under `scratch`. `refuse` per alias: "auth" or
 * "forwarding" (see fake-ssh.mjs). */
export function fakeHosts(scratch, aliases) {
  const bin = join(scratch, "bin")
  const hosts = join(scratch, "hosts")
  for (const directory of [bin, hosts])
    mkdirSync(directory, { recursive: true, mode: 0o700 })
  copyFileSync(join(here, "fake-systemctl.mjs"), join(bin, "systemctl"))
  copyFileSync(join(here, "fake-ssh.mjs"), join(bin, "ssh"))
  for (const name of ["systemctl", "ssh"]) chmodSync(join(bin, name), 0o755)
  writeFileSync(join(bin, "loginctl"), "#!/bin/sh\necho yes\n", { mode: 0o755 })
  const homes = {}
  for (const [alias, refuse] of Object.entries(aliases)) {
    const home = join(hosts, alias, "home")
    const run = join(hosts, alias, "run")
    mkdirSync(home, { recursive: true, mode: 0o700 })
    mkdirSync(run, { recursive: true, mode: 0o700 })
    writeFileSync(
      join(hosts, alias, "environment.json"),
      JSON.stringify({
        env: {
          PATH: `${bin}:${process.env.PATH}`,
          HOME: home,
          USER: `nessa-${alias}`,
          XDG_RUNTIME_DIR: run,
          NESSA_SYSTEMCTL_PROGRAM: join(bin, "systemctl"),
          NESSA_LOGINCTL_PROGRAM: join(bin, "loginctl"),
        },
        ...(refuse ? { refuse } : {}),
      }),
    )
    homes[alias] = home
  }
  const environmentOf = (alias) =>
    JSON.parse(readFileSync(join(hosts, alias, "environment.json"), "utf8")).env
  return {
    bin,
    homes,
    /** What the laptop's `nessa host` runs with to reach these hosts. */
    laptop: { NESSA_SSH_PROGRAM: join(bin, "ssh"), NESSA_FAKE_SSH_HOSTS: hosts },
    /** `nessa service status` on the host, read directly. */
    status(alias) {
      const result = spawnSync(
        join(homes[alias], ".nessa/host/current/nessa"),
        ["service", "status", "--nonce", `n${process.hrtime.bigint()}`],
        { env: environmentOf(alias), encoding: "utf8" },
      )
      const line = result.stdout
        .split("\n")
        .find((text) => text.startsWith("NESSA-RECEIPT "))
      return line ? JSON.parse(line.split(" ").slice(2).join(" ")) : null
    },
    /** Stop every host's gateway. */
    stop() {
      for (const alias of Object.keys(homes))
        spawnSync(join(bin, "systemctl"), ["--user", "stop", "nessa-host.service"], {
          env: environmentOf(alias),
        })
    },
  }
}

/** A host bundle of `nessa` named `version`; `broken` swaps in a `nessa`
 * that exits at once. */
export function hostBundle(scratch, nessa, version, { broken = false } = {}) {
  const tree = join(scratch, `runtime-${version}`)
  mkdirSync(tree, { recursive: true })
  if (broken) writeFileSync(join(tree, "nessa"), "#!/bin/sh\nexit 3\n", { mode: 0o755 })
  else copyFileSync(nessa, join(tree, "nessa"))
  chmodSync(join(tree, "nessa"), 0o755)
  writeFileSync(join(tree, "version.txt"), version)
  copyFileSync(join(root, "crates/nessa-sdk/data/models.json"), join(tree, "models.json"))
  for (const name of ["nessa-mcp", "node"])
    writeFileSync(join(tree, name), "#!/bin/sh\nexit 0\n", { mode: 0o755 })
  for (const agent of ["claude", "codex"])
    for (const name of [`${agent}-agent-acp`, `${agent}-acp`]) {
      const entry = join(
        tree,
        `${agent}-acp/node_modules/@agentclientprotocol/${name}/dist`,
      )
      mkdirSync(entry, { recursive: true })
      writeFileSync(join(entry, "index.js"), "")
    }
  const tar = spawnSync("tar", ["-C", tree, "-cf", "-", "."], { maxBuffer: 1 << 30 })
  if (tar.status !== 0) throw new Error(`tar failed: ${tar.stderr}`)
  const archive = join(scratch, `nessa-host-${version}.tar.zst`)
  writeFileSync(archive, zstdCompressSync(tar.stdout))
  return archive
}

/** Run `nessa host ... --json` and read its receipt. */
export function nessaHost(nessa, env, ...args) {
  const result = spawnSync(nessa, ["host", ...args, "--json"], {
    env,
    encoding: "utf8",
    timeout: 300_000,
  })
  let receipt = null
  try {
    receipt = JSON.parse(result.stdout.trim().split("\n").at(-1))
  } catch {}
  return { receipt, status: result.status, stderr: result.stderr.slice(-2000) }
}
