import { execFileSync, spawn, spawnSync } from "node:child_process"
import { randomBytes } from "node:crypto"
import {
  cpSync,
  existsSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  rmSync,
  writeFileSync,
} from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { createInterface } from "node:readline"
import { setTimeout as sleep } from "node:timers/promises"
import {
  exited,
  SERVER,
  startLocalGateway,
} from "../../../../scripts/mcp-test-server/local-gateway.mjs"
import { connectClient, scriptedLaunch } from "./gateway-stack.mjs"
import { freePort, repoRoot } from "./server.mjs"

export const TERM_ENDED_EXIT = 75

export async function startReplicaPair({
  postgres,
  agent = "claude",
  scenario,
  instance = "two-replica",
  ttlMs = 1500,
  environment = {},
  beforeListen,
}) {
  if (!postgres) throw new Error("the two-replica check needs a Postgres URL")
  const deployment = `stress-${randomBytes(6).toString("hex")}`
  const identity = workloadIdentity(deployment)
  const kms = await startFakeKms()
  const shared = {
    NESSA_DEPLOYMENT_DATABASE_URL: postgres,
    NESSA_DEPLOYMENT_ID: deployment,
    NESSA_LEASE_TTL_MS: String(ttlMs),
    ...kms.environment,
    ...environment,
    NESSA_WORKLOAD_IDENTITY_DIR: identity,
    NESSA_RELAY_LISTEN: "127.0.0.1:0",
  }
  const launch = scriptedLaunch(agent, { scenario })
  const first = await startLocalGateway({
    agent,
    port: await freePort(),
    instance,
    agentArgv: launch.command.argv,
    stagedRuntime: launch.command.stagedRuntime,
    semanticArgs: launch.command.semanticArgs,
    model: launch.command.model,
    path: launch.command.path,
    mcpServers: [{ name: SERVER, ...launch.mcp }],
    signedOut: launch.signedOut,
    environment: { ...shared, NESSA_REPLICA_SLOT: "a" },
    beforeListen,
  })
  const replicas = []
  const pair = {
    agent,
    postgres,
    instance,
    deployment,
    ttlMs,
    directory: first.directory,
    replicas,
    kms,
    async start(slot, changed = {}) {
      const port = await freePort()
      const environment = { ...first.environment, ...changed }
      for (const [name, value] of Object.entries(changed))
        if (value === undefined) delete environment[name]
      const child = spawn(first.executable, ["server"], {
        env: { ...environment, NESSA_PORT: String(port), NESSA_REPLICA_SLOT: slot },
        stdio: ["ignore", "pipe", "pipe"],
      })
      const replica = wrap(slot, port, child)
      replicas.push(replica)
      return replica
    },
    async leader(ms = 60_000) {
      const end = Date.now() + ms
      do {
        for (const replica of replicas)
          if (replica.running() && replica.leads() && (await replica.healthy()))
            return replica
        await sleep(200)
      } while (Date.now() < end)
      throw new Error(
        `no replica leads after ${ms} ms:\n${replicas.map((each) => each.describe()).join("\n")}`,
      )
    },
    connect(replica) {
      return connectClient({ url: replica.url, token: first.token }, instance)
    },
    sibling() {
      const name = `stress-${randomBytes(6).toString("hex")}`
      const certificates = workloadIdentity(name)
      const data = mkdtempSync(join(tmpdir(), "nessa-sibling-"))
      const config = join(
        first.environment.NESSA_STAGE,
        "instances",
        instance,
        "config.json",
      )
      mkdirSync(join(data, config, ".."), { recursive: true, mode: 0o700 })
      cpSync(join(first.directory, config), join(data, config))
      const env = {
        ...first.environment,
        NESSA_DATA_DIR: data,
        NESSA_DEPLOYMENT_ID: name,
        NESSA_WORKLOAD_IDENTITY_DIR: certificates,
        NESSA_REPLICA_SLOT: "sibling",
      }
      const started = []
      let token = null
      return {
        deployment: name,
        postgres,
        async start() {
          const port = await freePort()
          const child = spawn(first.executable, ["server"], {
            env: { ...env, NESSA_PORT: String(port) },
            stdio: ["ignore", "pipe", "pipe"],
          })
          const replica = wrap("sibling", port, child)
          started.push(replica)
          return replica
        },
        provision() {
          token = join(certificates, `owner-${randomBytes(4).toString("hex")}.token`)
          return this.command("auth", "init", "--local", "--owner-token-file", token)
        },
        connect(replica) {
          return connectClient({ url: replica.url, token }, instance)
        },
        async signIn(replica) {
          const answer = await fetch(`${replica.url}/browser/login`, {
            method: "POST",
            headers: {
              "content-type": "application/json",
              "x-nessa-browser": "1",
              origin: replica.url,
            },
            body: JSON.stringify({ token: readFileSync(token, "utf8").trim() }),
          })
          return answer.status
        },
        command(...args) {
          const ran = spawnSync(first.executable, args, {
            env,
            encoding: "utf8",
            timeout: 60_000,
          })
          const text = `${ran.stdout ?? ""}${ran.stderr ?? ""}`
          if (ran.status === null)
            throw new Error(`nessa ${args.join(" ")} did not finish: ${text}`)
          return { status: ran.status, text }
        },
        administer(...args) {
          const ran = spawnSync(first.executable, ["deployment", ...args], {
            env: {
              PATH: process.env.PATH,
              NESSA_DEPLOYMENT_DATABASE_URL: env.NESSA_DEPLOYMENT_DATABASE_URL,
              NESSA_DEPLOYMENT_ID: name,
            },
            encoding: "utf8",
            timeout: 60_000,
          })
          const text = `${ran.stdout ?? ""}${ran.stderr ?? ""}`
          if (ran.status === null)
            throw new Error(`nessa deployment ${args.join(" ")} did not finish: ${text}`)
          return { status: ran.status, text }
        },
        async close() {
          for (const replica of started) await replica.stop()
          rmSync(certificates, { recursive: true, force: true })
          rmSync(data, { recursive: true, force: true })
        },
      }
    },
    logs() {
      return replicas.map((each) => each.describe()).join("\n")
    },
    async close() {
      for (const replica of replicas.slice(1)) await replica.stop()
      await first.stop()
      kms.close()
      rmSync(identity, { recursive: true, force: true })
    },
  }
  replicas.push(
    Object.assign(wrap("a", Number(new URL(first.url).port), first.server, first.log), {
      stop: async () => {},
    }),
  )
  return pair
}

const ORG_KEY = "alias/nessa-stress-org"
const CELL_KEY = "alias/nessa-stress-cell"

export async function startFakeKms() {
  const binary = join(repoRoot, "target/debug/nessa-fake-kms")
  if (!existsSync(binary))
    throw new Error(
      "nessa-fake-kms is not built: cargo build -p nessa-kms-aws --features fake --bins",
    )
  const child = spawn(binary, ["--key", ORG_KEY, "--key", CELL_KEY], {
    stdio: ["pipe", "pipe", "inherit"],
  })
  const started = await new Promise((resolve, reject) => {
    createInterface({ input: child.stdout }).once("line", (line) =>
      resolve(JSON.parse(line)),
    )
    child.once("exit", (code) => reject(new Error(`nessa-fake-kms exited ${code}`)))
  })
  const switched = async (to) => {
    const answer = await fetch(`${started.endpoint}/__fake/switch`, {
      method: "POST",
      body: to,
    })
    if (!answer.ok) throw new Error(`the fake KMS answered ${answer.status} to ${to}`)
    return Number(await answer.text())
  }
  return {
    environment: {
      NESSA_KMS_KEY_ID: ORG_KEY,
      NESSA_CELL_KMS_KEY_ID: CELL_KEY,
      NESSA_KMS_REGION: started.region,
      NESSA_KMS_ENDPOINT: started.endpoint,
      AWS_ACCESS_KEY_ID: started.accessKey,
      AWS_SECRET_ACCESS_KEY: started.secretKey,
    },
    down: () => switched("down"),
    up: () => switched("up"),
    calls: () => switched("calls"),
    close: () => child.stdin.end(),
  }
}

function workloadIdentity(deployment) {
  const directory = mkdtempSync(join(tmpdir(), "nessa-workload-"))
  const name = `${deployment}.replicas.nessa.internal`
  const openssl = (...args) =>
    execFileSync("openssl", args, { cwd: directory, stdio: "pipe" })
  const ec = ["-newkey", "ec", "-pkeyopt", "ec_paramgen_curve:prime256v1", "-nodes"]
  openssl(
    "req",
    "-x509",
    ...ec,
    "-keyout",
    "ca.key",
    "-out",
    "ca.pem",
    "-days",
    "1",
    "-subj",
    "/CN=two-replica CA",
  )
  openssl("req", ...ec, "-keyout", "key.pem", "-out", "leaf.csr", "-subj", `/CN=${name}`)
  writeFileSync(
    join(directory, "leaf.ext"),
    `subjectAltName=DNS:${name}\nextendedKeyUsage=serverAuth,clientAuth\nbasicConstraints=CA:FALSE\n`,
  )
  openssl(
    "x509",
    "-req",
    "-in",
    "leaf.csr",
    "-CA",
    "ca.pem",
    "-CAkey",
    "ca.key",
    "-CAcreateserial",
    "-out",
    "cert.pem",
    "-days",
    "1",
    "-extfile",
    "leaf.ext",
  )
  return directory
}

function wrap(slot, port, child, existingLog) {
  const output = []
  if (!existingLog)
    for (const stream of [child.stdout, child.stderr]) {
      stream.setEncoding("utf8")
      stream.on("data", (chunk) => output.push(chunk))
    }
  const log = existingLog ?? (() => output.join(""))
  return {
    slot,
    port,
    child,
    url: `http://127.0.0.1:${port}`,
    log,
    running: () => child.exitCode === null && child.signalCode === null,
    async healthy() {
      try {
        const answer = await fetch(`http://127.0.0.1:${port}/health`, {
          signal: AbortSignal.timeout(1_000),
        })
        return answer.ok
      } catch {
        return false
      }
    },
    leads: () => /leading the deployment/.test(log()),
    standingBy: () => /standing by: relaying sockets to the leader/.test(log()),
    epoch() {
      const found = [...log().matchAll(/leading the deployment.*?epoch[=:" ]+(\d+)/g)]
      return found.length ? Number(found.at(-1)[1]) : null
    },
    pause: () => child.kill("SIGSTOP"),
    resume: () => child.kill("SIGCONT"),
    kill: () => child.kill("SIGKILL"),
    exited: (ms) => exited(child, ms),
    async stop() {
      if (child.exitCode !== null || child.signalCode !== null) return
      child.kill("SIGCONT")
      child.kill("SIGTERM")
      if (!(await exited(child, 10_000))) child.kill("SIGKILL")
      await exited(child, 5_000)
    },
    describe() {
      return `--- replica ${slot} (pid ${child.pid}, exit ${child.exitCode ?? child.signalCode ?? "running"}) ---\n${log().slice(-12000)}`
    },
  }
}

export async function viewUntil(client, conversationId, check, ms) {
  const end = Date.now() + ms
  let view = null
  let failed = null
  do {
    view = await client.conversation.read(conversationId).catch((error) => {
      failed = error
      return view
    })
    if (view && check(view)) return view
    await sleep(250)
  } while (Date.now() < end)
  return view ?? { unreadable: String(failed?.message ?? failed) }
}
