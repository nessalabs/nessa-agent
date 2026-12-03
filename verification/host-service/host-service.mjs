#!/usr/bin/env node
import { spawnSync } from "node:child_process"
import { randomBytes, createHash } from "node:crypto"
import {
  chmodSync,
  copyFileSync,
  existsSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  rmSync,
  writeFileSync,
} from "node:fs"
import { tmpdir } from "node:os"
import { dirname, join, resolve } from "node:path"
import { fileURLToPath } from "node:url"
import { zstdCompressSync } from "node:zlib"

const here = dirname(fileURLToPath(import.meta.url))
const root = resolve(here, "../..")
const nessa = resolve(process.argv[2] ?? join(root, "target/debug/nessa"))
if (!existsSync(nessa)) throw new Error(`no nessa binary at ${nessa}`)

const scratch = mkdtempSync(join(tmpdir(), "nessa-host-service-"))
const home = join(scratch, "home")
const runtimeDirectory = join(scratch, "run")
const bin = join(scratch, "bin")
for (const directory of [home, runtimeDirectory, bin])
  mkdirSync(directory, { recursive: true, mode: 0o700 })
copyFileSync(join(here, "fake-systemctl.mjs"), join(bin, "systemctl"))
chmodSync(join(bin, "systemctl"), 0o755)
writeFileSync(join(bin, "loginctl"), "#!/bin/sh\necho yes\n", { mode: 0o755 })
writeFileSync(join(scratch, "machine-id"), "")

const environment = {
  PATH: `${bin}:${process.env.PATH}`,
  HOME: home,
  USER: "nessa-host-test",
  XDG_RUNTIME_DIR: runtimeDirectory,
  NESSA_SYSTEMCTL_PROGRAM: join(bin, "systemctl"),
  NESSA_LOGINCTL_PROGRAM: join(bin, "loginctl"),
}
const uploads = join(home, ".nessa/host/uploads")
mkdirSync(uploads, { recursive: true, mode: 0o700 })

let failures = 0
function check(condition, label, detail) {
  console.log(`${condition ? "ok  " : "FAIL"} ${label}`)
  if (!condition) {
    failures += 1
    if (detail !== undefined)
      console.log(typeof detail === "string" ? detail : JSON.stringify(detail, null, 2))
  }
}

function service(action, ...flags) {
  const nonce = randomBytes(8).toString("hex")
  const result = spawnSync(nessa, ["service", action, "--nonce", nonce, ...flags], {
    env: environment,
    encoding: "utf8",
    timeout: 240_000,
  })
  const line = result.stdout
    .split("\n")
    .find((text) => text.startsWith(`NESSA-RECEIPT ${nonce} `))
  const receipt = line ? JSON.parse(line.slice(`NESSA-RECEIPT ${nonce} `.length)) : null
  return { receipt, status: result.status, stderr: result.stderr, nonce }
}

function bundle(version, { broken = false } = {}) {
  const tree = join(scratch, `runtime-${version}`)
  mkdirSync(tree, { recursive: true })
  if (broken) writeFileSync(join(tree, "nessa"), "#!/bin/sh\nexit 3\n", { mode: 0o755 })
  else copyFileSync(nessa, join(tree, "nessa"))
  chmodSync(join(tree, "nessa"), 0o755)
  writeFileSync(join(tree, "version.txt"), version)
  copyFileSync(join(root, "crates/nessa-sdk/data/models.json"), join(tree, "models.json"))
  for (const name of ["nessa-mcp", "node"])
    writeFileSync(join(tree, name), "#!/bin/sh\nexit 0\n", { mode: 0o755 })
  for (const agent of ["claude", "codex"]) {
    const entry = join(
      tree,
      `${agent}-acp/node_modules/@agentclientprotocol/${agent}-agent-acp/dist`,
    )
    const codexEntry = join(
      tree,
      `${agent}-acp/node_modules/@agentclientprotocol/${agent}-acp/dist`,
    )
    for (const directory of [entry, codexEntry]) {
      mkdirSync(directory, { recursive: true })
      writeFileSync(join(directory, "index.js"), "")
    }
  }
  const tar = spawnSync("tar", ["-C", tree, "-cf", "-", "."], { maxBuffer: 1 << 30 })
  if (tar.status !== 0) throw new Error(`tar failed: ${tar.stderr}`)
  const archive = join(uploads, `nessa-host-${version}.tar.zst`)
  writeFileSync(archive, zstdCompressSync(tar.stdout))
  const sha256 = createHash("sha256").update(readFileSync(archive)).digest("hex")
  return { archive, sha256, version }
}

function install(item) {
  const staged = service(
    "stage",
    "--archive",
    item.archive,
    "--sha256",
    item.sha256,
    "--version",
    item.version,
  )
  check(staged.receipt?.ok === true, `stage ${item.version}`, staged)
  const name = staged.receipt?.version
  const activated = service("activate", "--version", name)
  return { name, activated }
}

function health(listening) {
  const socket = spawnSync(
    "curl",
    ["-sS", "--unix-socket", listening.socket, "http://nessa/health"],
    {
      encoding: "utf8",
    },
  )
  const tcp = spawnSync("curl", ["-sS", `http://${listening.tcp}/health`], {
    encoding: "utf8",
  })
  return { socket: socket.status === 0, tcp: tcp.status === 0 }
}

function callAs(listening, credentialFile) {
  const [host, port] = listening.tcp.split(":")
  const result = spawnSync(nessa, ["doctor", "--credential-file", credentialFile], {
    env: {
      ...environment,
      NESSA_HOST: host,
      NESSA_PORT: port,
      NESSA_STAGE: "prod",
      NESSA_DATA_DIR: join(home, ".nessa/host/data"),
    },
    encoding: "utf8",
    timeout: 60_000,
  })
  return result
}

try {
  const before = service("status")
  check(
    before.receipt?.ok === true && before.receipt.current === null,
    "status before install",
    before,
  )

  const first = install(bundle("0.0.1"))
  check(first.activated.receipt?.ok === true, "activate 0.0.1", first.activated)
  const status = service("status").receipt
  check(
    status?.current === first.name && status.serving && !status.needsRepair,
    "status after install",
    status,
  )
  const listening = status?.listening
  const answers = listening ? health(listening) : {}
  check(answers.socket && answers.tcp, "health over the unix socket and TCP", answers)
  check(
    existsSync(join(home, ".nessa/host/receipts", `${first.activated.nonce}.json`)),
    "activate receipt kept on disk",
  )

  const identity = service("identity").receipt
  check(
    identity?.gatewayId === listening?.gatewayId,
    "identity names the running gateway",
    identity,
  )
  const issued = service(
    "credential",
    "--gateway",
    identity?.gatewayId ?? "",
    "--client",
    "laptop",
  )
  check(
    issued.receipt?.ok === true && issued.receipt.credential,
    "credential issued",
    issued,
  )
  const kept = JSON.parse(
    readFileSync(join(home, ".nessa/host/receipts", `${issued.nonce}.json`), "utf8"),
  )
  check(
    kept.operation === "credential" &&
      kept.arguments.client === "laptop" &&
      kept.initiator.user === "nessa-host-test" &&
      kept.before?.state?.current === first.name &&
      kept.outcome.ok &&
      kept.outcome.credentialId === issued.receipt?.credentialId &&
      !JSON.stringify(kept).includes(issued.receipt?.credential ?? "-"),
    "the kept receipt records the call and holds no secret",
    kept,
  )
  const wrong = service(
    "credential",
    "--gateway",
    "gw-somebody-else",
    "--client",
    "laptop",
  )
  check(
    wrong.receipt?.refusal === "wrongGateway",
    "credential for another gateway refused",
    wrong.receipt,
  )
  const firstFile = join(scratch, "first.credential")
  writeFileSync(firstFile, issued.receipt?.credential ?? "", { mode: 0o600 })
  const firstCall = callAs(listening, firstFile)
  check(
    firstCall.status === 0,
    "issued credential signs in",
    firstCall.stderr || firstCall.stdout,
  )
  const again = service(
    "credential",
    "--gateway",
    identity?.gatewayId ?? "",
    "--client",
    "laptop",
  )
  check(again.receipt?.ok === true, "credential issued again", again)
  const revokedCall = callAs(listening, firstFile)
  check(
    revokedCall.status !== 0,
    "earlier credential for that client is revoked",
    revokedCall.stdout,
  )
  const secondFile = join(scratch, "second.credential")
  writeFileSync(secondFile, again.receipt?.credential ?? "", { mode: 0o600 })
  const secondCall = callAs(listening, secondFile)
  check(
    secondCall.status === 0,
    "new credential signs in",
    secondCall.stderr || secondCall.stdout,
  )

  const marker = join(home, ".nessa/host/data/host-service-marker")
  writeFileSync(marker, "kept")
  const broken = install(bundle("0.0.2", { broken: true }))
  check(
    broken.activated.receipt?.refusal === "health_failed_rolled_back",
    "broken 0.0.2 rolls back",
    broken.activated.receipt,
  )
  const afterRollback = service("status").receipt
  check(
    afterRollback?.current === first.name &&
      afterRollback.serving &&
      !afterRollback.needsRepair,
    "0.0.1 serves again after the rollback",
    afterRollback,
  )
  check(existsSync(marker), "data written before the failed update is kept")

  const third = install(bundle("0.0.3"))
  check(
    third.activated.receipt?.ok === true &&
      third.activated.receipt.previous === first.name,
    "activate 0.0.3",
    third.activated.receipt,
  )
  check(existsSync(marker), "data carried into 0.0.3")
  const now = service("status").receipt

  const second = spawnSync(
    join(home, ".nessa/host/current/nessa"),
    ["server", "--provision-local"],
    {
      env: {
        ...environment,
        NESSA_STAGE: "prod",
        NESSA_HOST: "127.0.0.1",
        NESSA_PORT: "0",
        NESSA_DATA_DIR: join(home, ".nessa/host/data"),
      },
      encoding: "utf8",
      timeout: 60_000,
    },
  )
  check(
    second.status === 29 && second.stderr.includes("namespace_in_use"),
    "a second gateway on the same data is refused",
    { status: second.status, stderr: second.stderr.slice(-400) },
  )
  check(
    service("status").receipt?.listening?.pid === now?.listening?.pid,
    "the running gateway is untouched",
  )

  process.kill(now.listening.pid, "SIGKILL")
  const repaired = service("repair")
  check(
    repaired.receipt?.ok === true && repaired.receipt.running === third.name,
    "repair restarts after kill -9",
    repaired.receipt,
  )

  const pruned = service("prune")
  check(
    pruned.receipt?.ok === true && pruned.receipt.kept.includes(third.name),
    "prune keeps current",
    pruned.receipt,
  )
  const removed = service("uninstall")
  check(removed.receipt?.ok === true, "uninstall", removed.receipt)
  check(
    existsSync(join(home, ".nessa/host/data")),
    "uninstall without --purge keeps data",
  )
  check(
    !existsSync(join(home, ".config/systemd/user/nessa-host.service")),
    "uninstall removes the unit",
  )
  const back = service("repair")
  check(
    back.receipt?.ok === true &&
      back.receipt.running === third.name &&
      existsSync(marker),
    "repair after uninstall serves the kept install and data",
    back.receipt,
  )
  const purged = service("uninstall", "--purge")
  const purgeReceipt = JSON.parse(
    readFileSync(join(home, ".nessa/host/receipts", `${purged.nonce}.json`), "utf8"),
  )
  check(
    purgeReceipt.before?.state?.current === third.name &&
      purgeReceipt.before.versions.includes(third.name) &&
      purgeReceipt.after?.state === null,
    "the purge receipt names the install it removed",
    purgeReceipt,
  )
  check(
    purged.receipt?.ok === true && !existsSync(join(home, ".nessa/host/data")),
    "uninstall --purge removes the data",
    purged.receipt,
  )
} finally {
  spawnSync(join(bin, "systemctl"), ["--user", "stop", "nessa-host.service"], {
    env: environment,
  })
  if (failures === 0 && !process.env.KEEP)
    rmSync(scratch, { recursive: true, force: true })
  else console.log(`kept ${scratch}`)
}
console.log(
  failures === 0 ? "host service: all checks passed" : `host service: ${failures} failed`,
)
process.exit(failures === 0 ? 0 : 1)
