#!/usr/bin/env node
import { spawn, spawnSync } from "node:child_process"
import {
  existsSync,
  mkdirSync,
  mkdtempSync,
  readdirSync,
  readFileSync,
  rmSync,
  symlinkSync,
  writeFileSync,
} from "node:fs"
import { createServer } from "node:net"
import { tmpdir } from "node:os"
import { dirname, join, resolve } from "node:path"
import { setTimeout as sleep } from "node:timers/promises"
import { fileURLToPath } from "node:url"
import { fakeHosts, hostBundle, nessaHost as runHost } from "./fake-hosts.mjs"

const here = dirname(fileURLToPath(import.meta.url))
const root = resolve(here, "../..")
const nessa = resolve(process.argv[2] ?? join(root, "target/debug/nessa"))
if (!existsSync(nessa)) throw new Error(`no nessa binary at ${nessa}`)

const scratch = mkdtempSync(join(tmpdir(), "nessa-remote-host-"))
const laptop = join(scratch, "laptop")
mkdirSync(laptop, { recursive: true, mode: 0o700 })
const fakes = fakeHosts(scratch, { box: null, walled: "forwarding", stranger: "auth" })
const { bin } = fakes
const boxHome = fakes.homes.box
const opened = join(scratch, "opened.txt")
writeFileSync(
  join(bin, "browser"),
  `#!/bin/sh\nsed -n 's/.*url=\\([^"]*\\)".*/\\1/p' "$1" > ${opened}\n`,
  { mode: 0o755 },
)
mkdirSync(join(laptop, ".ssh"), { recursive: true, mode: 0o700 })
writeFileSync(join(laptop, ".ssh/config"), "Host box walled\n  User nessa\nHost *.corp\n")

async function freePort() {
  return new Promise((done) => {
    const server = createServer()
    server.listen(0, "127.0.0.1", () => {
      const { port } = server.address()
      server.close(() => done(port))
    })
  })
}

const port = await freePort()
const passphrase = join(scratch, "passphrase")
writeFileSync(passphrase, "remote-host-verification-passphrase\n", { mode: 0o600 })
const laptopEnvironment = {
  PATH: `${bin}:${process.env.PATH}`,
  HOME: laptop,
  NESSA_STAGE: "prod",
  NESSA_HOST: "127.0.0.1",
  NESSA_PORT: String(port),
  NESSA_DATA_DIR: join(laptop, "data"),
  ...fakes.laptop,
  NESSA_BROWSER_PROGRAM: join(bin, "browser"),
}

let failures = 0
function check(condition, label, detail) {
  console.log(`${condition ? "ok  " : "FAIL"} ${label}`)
  if (!condition) {
    failures += 1
    if (detail !== undefined)
      console.log(typeof detail === "string" ? detail : JSON.stringify(detail, null, 2))
  }
}

const bundle = (version, options) => hostBundle(scratch, nessa, version, options)
const nessaHost = (...args) => runHost(nessa, laptopEnvironment, ...args)

function call(method, params = {}) {
  const result = spawnSync(nessa, ["call", method, "--params", JSON.stringify(params)], {
    env: laptopEnvironment,
    encoding: "utf8",
    timeout: 60_000,
  })
  try {
    return JSON.parse(result.stdout)
  } catch {
    return { stdout: result.stdout, stderr: result.stderr }
  }
}

const hostStatus = () => fakes.status("box")

const gateway = spawn(
  nessa,
  ["server", "--provision-local", "--vault-passphrase-file", passphrase],
  { env: laptopEnvironment, stdio: ["ignore", "ignore", "pipe"] },
)
let gatewayLog = ""
gateway.stderr.on("data", (chunk) => (gatewayLog = (gatewayLog + chunk).slice(-8000)))

try {
  let up = false
  for (let i = 0; i < 300 && !up; i += 1) {
    up = spawnSync("curl", ["-sf", `http://127.0.0.1:${port}/health`]).status === 0
    if (!up) await sleep(200)
  }
  check(up, "the laptop gateway answers", gatewayLog)

  const listed = nessaHost("list")
  const names = listed.receipt?.hosts?.map((row) => row.name)
  check(
    listed.receipt?.ok &&
      names?.join(",") === "box,walled" &&
      listed.receipt.hosts[0].added === false &&
      listed.receipt.hosts[0].resolves === "nessa@box.test:22",
    "list names the concrete hosts in ~/.ssh/config",
    listed,
  )

  const added = nessaHost("add", "box", "--bundle", bundle("0.0.1"))
  check(added.receipt?.ok && added.receipt.version === "0.0.1", "add box", added)
  const gatewayId = added.receipt?.gatewayId
  const rows = call("remote.list").items ?? []
  check(
    rows.length === 1 &&
      rows[0].sshAlias === "box" &&
      rows[0].gatewayId === gatewayId &&
      rows[0].buildVersion &&
      !JSON.stringify(rows).includes("credential"),
    "the laptop gateway keeps box, without its credential in the list",
    rows,
  )

  const status = nessaHost("status", "box")
  check(
    status.receipt?.ok && status.receipt.added && status.receipt.matches === true,
    "status matches the registered gateway",
    status,
  )

  symlinkSync(
    join(fakes.laptop.NESSA_FAKE_SSH_HOSTS, "box"),
    join(fakes.laptop.NESSA_FAKE_SSH_HOSTS, "box-alt"),
  )
  const alias = nessaHost("add", "box-alt", "--bundle", bundle("0.0.1"))
  check(
    alias.receipt?.refusal === "already_added" &&
      (call("remote.list").items ?? []).length === 1,
    "a second ssh name for box is refused before it mints",
    alias,
  )

  const broken = nessaHost("update", "box", "--bundle", bundle("0.0.2", { broken: true }))
  check(
    broken.receipt?.refusal === "health_failed_rolled_back" && broken.status !== 0,
    "a broken update rolls back",
    broken,
  )
  const afterRollback = hostStatus()
  check(
    afterRollback?.serving && afterRollback.current === added.receipt?.installed,
    "0.0.1 serves again on the host",
    afterRollback,
  )

  const updated = nessaHost("update", "box", "--bundle", bundle("0.0.3"))
  check(
    updated.receipt?.ok &&
      updated.receipt.version === "0.0.3" &&
      updated.receipt.gatewayId === gatewayId,
    "update to 0.0.3 keeps the gateway",
    updated,
  )
  const uploads = join(boxHome, ".nessa/host/uploads")
  check(
    !existsSync(uploads) || readdirSync(uploads).length === 0,
    "each run removes its own upload",
  )
  const again = nessaHost("add", "box", "--bundle", bundle("0.0.3"))
  check(again.receipt?.ok, "adding an added host again only confirms it", again)
  check((call("remote.list").items ?? []).length === 1, "still one registration")

  const opener = spawn(nessa, ["host", "open", "box", "--json"], {
    env: laptopEnvironment,
    stdio: ["ignore", "pipe", "pipe"],
  })
  let openOut = ""
  let openErr = ""
  opener.stdout.on("data", (chunk) => (openOut += chunk))
  opener.stderr.on("data", (chunk) => (openErr += chunk))
  for (let i = 0; i < 300 && !existsSync(opened); i += 1) await sleep(100)
  const link = existsSync(opened) ? readFileSync(opened, "utf8").trim() : ""
  check(
    /^http:\/\/127\.0\.0\.1:\d+\/#login=[0-9a-f]{64}$/.test(link),
    "open hands the browser a sign-in link",
    { link, openErr },
  )
  const page = link
    ? spawnSync(
        "curl",
        ["-s", "-o", "/dev/null", "-w", "%{http_code}", link.split("#")[0] + "health"],
        { encoding: "utf8" },
      )
    : { stdout: "" }
  check(
    page.stdout === "200",
    "the browser's address reaches the host's gateway",
    page.stdout,
  )
  opener.kill("SIGINT")
  const openStatus = await new Promise((done) => opener.on("exit", done))
  const ended = (() => {
    try {
      return JSON.parse(openOut.trim().split("\n").at(-1))
    } catch {
      return null
    }
  })()
  check(
    openStatus === 0 && ended?.ok && /^browser-/.test(ended.revoked ?? ""),
    "closing open revokes the browser's credential",
    { openStatus, openOut, openErr },
  )

  const walled = nessaHost("add", "walled", "--bundle", bundle("0.0.3"))
  check(
    walled.receipt?.refusal === "forwarding_disabled",
    "a host that refuses forwarding is named",
    walled,
  )
  const stranger = nessaHost("add", "stranger", "--bundle", bundle("0.0.3"))
  check(
    stranger.receipt?.refusal === "needs_interactive_auth",
    "a host that needs a password is named, not retried",
    stranger,
  )
  check(
    (call("remote.list").items ?? []).length === 1,
    "refused hosts are not registered",
  )

  const hostsDir = fakes.laptop.NESSA_FAKE_SSH_HOSTS
  const boxEnvironment = readFileSync(join(hostsDir, "box", "environment.json"), "utf8")
  writeFileSync(
    join(hostsDir, "box", "environment.json"),
    readFileSync(join(hostsDir, "walled", "environment.json"), "utf8"),
  )
  const elsewhere = nessaHost("remove", "box", "--uninstall")
  writeFileSync(join(hostsDir, "box", "environment.json"), boxEnvironment)
  check(
    elsewhere.receipt?.refusal === "wrongGateway" &&
      (call("remote.list").items ?? []).length === 1 &&
      existsSync(join(boxHome, ".config/systemd/user/nessa-host.service")),
    "remove --uninstall of a name that now reaches another host changes nothing",
    elsewhere,
  )
  const removed = nessaHost("remove", "box", "--uninstall")
  check(removed.receipt?.ok, "remove --uninstall", removed)
  check((call("remote.list").items ?? []).length === 0, "box is forgotten")
  check(
    !existsSync(join(boxHome, ".config/systemd/user/nessa-host.service")) &&
      existsSync(join(boxHome, ".nessa/host/data")),
    "the host's unit is gone and its data kept",
  )
  const notAdded = nessaHost("update", "box", "--bundle", bundle("0.0.3"))
  check(
    notAdded.receipt?.refusal === "not_added",
    "update of a forgotten host is refused",
    notAdded,
  )
} finally {
  gateway.kill("SIGTERM")
  fakes.stop()
  await new Promise((done) =>
    gateway.exitCode === null ? gateway.on("exit", done) : done(),
  )
  if (failures === 0 && !process.env.KEEP)
    rmSync(scratch, { recursive: true, force: true })
  else console.log(`kept ${scratch}`)
}
console.log(
  failures === 0 ? "remote host: all checks passed" : `remote host: ${failures} failed`,
)
process.exit(failures === 0 ? 0 : 1)
