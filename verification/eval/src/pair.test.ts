import assert from "node:assert/strict"
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs"
import { tmpdir } from "node:os"
import { dirname, join } from "node:path"
import { test } from "node:test"
import { NotReachedError } from "./api.ts"
import { repoRoot } from "./capabilities.ts"
import { gateway } from "./gateway.ts"
import {
  authEnvironment,
  databaseUrl,
  jsonLine,
  kmsEnvironment,
  kmsLaunch,
  replicaDns,
  replicaEpoch,
  replicaRole,
  TERM_ENDED_EXIT,
  waitForSingleLeader,
  writeWorkloadIdentity,
} from "./pair.ts"
import { realTimer } from "./time.ts"
import { systemProcesses } from "./process.ts"

test("a store URL through a link keeps the database and points at that link", () => {
  assert.equal(
    databaseUrl("postgres://postgres:postgres@localhost:5432/postgres", 4400),
    "postgres://postgres:postgres@127.0.0.1:4400/postgres",
  )
})

test("a replica that is stopping is not still the leader, even when the lead line is earlier in the log", () => {
  assert.equal(replicaRole("leading the deployment"), "leader")
  assert.equal(replicaRole("standing by: relaying sockets to the leader"), "standby")
  assert.equal(
    replicaRole("leading the deployment\nanother replica leads the deployment; stopping"),
    "stopping",
  )
  assert.equal(replicaRole("stopping\nleading the deployment"), "leader")
  assert.equal(replicaRole(""), "unknown")
})

test("a replica's epoch is the one it last said it leads at, in text or JSON logs", () => {
  assert.equal(replicaEpoch(""), null)
  assert.equal(replicaEpoch("standing by: relaying sockets to the leader"), null)
  assert.equal(
    replicaEpoch(
      "INFO leading the deployment epoch=3\nstopping\nINFO leading the deployment epoch=5",
    ),
    5,
  )
  assert.equal(
    replicaEpoch('{"fields":{"message":"leading the deployment","epoch":12}}'),
    12,
  )
})

test("the fake KMS is the binary itself, with its stdin held open rather than fed forever", () => {
  const launch = kmsLaunch("/usr/local/bin/nessa-fake-kms")
  assert.equal(launch.command, "/usr/local/bin/nessa-fake-kms")
  assert.equal(JSON.stringify(launch).includes("/dev/zero"), false)
  assert.deepEqual(launch.args, [
    "--key",
    "alias/nessa-stress-org",
    "--key",
    "alias/nessa-stress-cell",
  ])
  const env = kmsEnvironment(
    JSON.stringify({
      endpoint: "http://127.0.0.1:9",
      accessKey: "key",
      secretKey: "secret",
      region: "us-east-1",
    }),
  )
  assert.match(env, /^NESSA_KMS_ENDPOINT=http:\/\/127\.0\.0\.1:9$/m)
  assert.match(env, /^AWS_ACCESS_KEY_ID=key$/m)
  assert.equal(jsonLine('{"endpoint":"http://127.0.0.1:9"}'), undefined)
  assert.equal(
    jsonLine('{"endpoint":"http://127.0.0.1:9"}\n'),
    '{"endpoint":"http://127.0.0.1:9"}',
  )
  assert.throws(
    () =>
      kmsEnvironment(
        '{"endpoint":"http://evil host","region":"us-east-1","accessKey":"key","secretKey":"secret"}',
      ),
    /single token/,
  )
})

test("the planned stop and the replica name are the product's own", () => {
  const leader = readFileSync(
    join(repoRoot, "crates/nessa-server/src/composition/leader.rs"),
    "utf8",
  )
  const code = /const TERM_ENDED_EXIT:\s*i32\s*=\s*(\d+)/.exec(leader)?.[1]
  assert.equal(Number(code), TERM_ENDED_EXIT)
  const label = readFileSync(
    join(repoRoot, "crates/nessa-deployment/src/domain/label.rs"),
    "utf8",
  )
  assert.match(label, /format!\("\{\}\.replicas\.nessa\.internal"/)
  assert.equal(replicaDns("evalabc"), "evalabc.replicas.nessa.internal")
})

test("workload identity is a certificate the deployment name can present", () => {
  const directory = mkdtempSync(join(tmpdir(), "nessa-eval-identity-"))
  const processes = systemProcesses()
  try {
    writeWorkloadIdentity(
      directory,
      "evalabcdef0123",
      (command, args, env) => processes.run(command, args, env, "identity"),
      process.env.PATH ?? "",
    )
    const cert = readFileSync(join(directory, "cert.pem"), "utf8")
    const key = readFileSync(join(directory, "key.pem"), "utf8")
    const ca = readFileSync(join(directory, "ca.pem"), "utf8")
    assert.match(cert, /BEGIN CERTIFICATE/)
    assert.match(key, /BEGIN PRIVATE KEY|BEGIN EC PRIVATE KEY/)
    assert.match(ca, /BEGIN CERTIFICATE/)
  } finally {
    rmSync(directory, { recursive: true, force: true })
  }
})

test("deployment auth init uses the Postgres URL and the fake key service", () => {
  const env = authEnvironment(
    { NESSA_DATA_DIR: "/data", PATH: "/bin" },
    { NESSA_DEPLOYMENT_ID: "evalabc" },
    "postgres://postgres:postgres@localhost:5432/postgres",
    JSON.stringify({
      endpoint: "http://127.0.0.1:9",
      region: "us-east-1",
      accessKey: "key",
      secretKey: "secret",
    }),
  )
  assert.equal(
    env.NESSA_DEPLOYMENT_DATABASE_URL,
    "postgres://postgres:postgres@localhost:5432/postgres",
  )
  assert.equal(env.NESSA_REPLICA_SLOT, "a")
  assert.equal(env.NESSA_DEPLOYMENT_ID, "evalabc")
  assert.equal(env.NESSA_KMS_ENDPOINT, "http://127.0.0.1:9")
  assert.equal(env.NESSA_DATA_DIR, "/data")
})

test("pair and postgres keep the existing variant shape and name what they provide", () => {
  const pair = gateway.pair()
  assert.equal(pair.name, "pair")
  assert.equal(pair.capabilities.hasPostgres, true)
  for (const name of ["world.pair", "world.postgres", "fault.partition"] as const)
    assert.ok(pair.provides.includes(name), name)
  const postgres = gateway.postgres()
  assert.equal(postgres.name, "postgres")
  assert.equal(postgres.capabilities.hasPostgres, true)
  assert.ok(postgres.provides.includes("world.postgres"))
  assert.equal(postgres.provides.includes("world.pair"), false)
  assert.equal(postgres.provides.includes("fault.partition"), false)
})

test("a pair's HTTP port and store link are different, and both worlds keep the gateway's processes", async () => {
  const root = mkdtempSync(join(tmpdir(), "nessa-eval-pair-"))
  const host = {
    PATH: process.env.PATH,
    NESSA_EVAL_POSTGRES_URL: "postgres://postgres:postgres@127.0.0.1:1/postgres",
  }
  const processes = systemProcesses()
  const run = (
    command: string,
    args: readonly string[],
    env: Readonly<Record<string, string>>,
  ) => processes.run(command, args, env, "pair-prepare")
  const context = {
    worldId: "w",
    controlDir: join(root, "control"),
    build: "stress" as const,
    run,
  }
  const prepared = await gateway.pair({ host }).prepare(context)
  mkdirSync(join(root, "single"))
  const single = await gateway.postgres({ host }).prepare({
    ...context,
    controlDir: join(root, "single", "control"),
  })
  try {
    const link = prepared.processes.find((spec) => spec.name === "link-a")
    const replica = prepared.processes.find((spec) => spec.name === "replica-a")
    assert.ok(link)
    assert.ok(replica)
    const listen = link.args[1]
    assert.notEqual(replica.env.NESSA_PORT, listen)
    assert.equal(new URL(replica.env.NESSA_DEPLOYMENT_DATABASE_URL ?? "").port, listen)
    assert.equal(new URL(prepared.gateway.url).port, replica.env.NESSA_PORT)
    const kept = join(prepared.gateway.directory, "kept", "terminal.json")
    mkdirSync(dirname(kept), { recursive: true })
    writeFileSync(kept, JSON.stringify({ owner: "nessa-gateway", os_pid: 4242 }))
    assert.deepEqual(replica.leaves?.(), [4242])
    const kms = prepared.processes.find((spec) => spec.name === "kms")
    assert.equal(kms?.holdStdin, true)
    assert.equal(
      single.processes.some((spec) => spec.name.startsWith("link-")),
      false,
    )
    const gatewayProcess = single.processes.find((spec) => spec.name === "gateway")
    assert.equal(typeof gatewayProcess?.leaves, "function")
  } finally {
    await prepared.dispose()
    await single.dispose()
    rmSync(root, { recursive: true, force: true })
  }
})

test("waitForSingleLeader returns only once exactly one replica leads", async () => {
  const roles: Array<"leader" | "standby" | "stopping" | "unknown"> = [
    "unknown",
    "unknown",
  ]
  let done = false
  const pending = waitForSingleLeader(() => roles, new AbortController().signal).then(
    () => {
      done = true
    },
  )
  await realTimer().sleep(60)
  assert.equal(done, false)
  roles[0] = "leader"
  roles[1] = "leader"
  await realTimer().sleep(60)
  assert.equal(done, false)
  roles[1] = "standby"
  await pending
  assert.equal(done, true)
})

test("a pair replica stays unready until exactly one log says it leads", async () => {
  const root = mkdtempSync(join(tmpdir(), "nessa-eval-pair-ready-"))
  const host = {
    PATH: process.env.PATH,
    NESSA_EVAL_POSTGRES_URL: "postgres://postgres:postgres@127.0.0.1:1/postgres",
  }
  const processes = systemProcesses()
  const prepared = await gateway.pair({ host }).prepare({
    worldId: "w",
    controlDir: join(root, "control"),
    build: "stress",
    run: (command, args, env) => processes.run(command, args, env, "pair-ready"),
  })
  const replica = prepared.processes.find((spec) => spec.name === "replica-b")
  assert.ok(replica)
  const port = Number(replica.env.NESSA_PORT)
  const { createServer } = await import("node:http")
  const server = createServer((_request, response) => {
    response.writeHead(200)
    response.end("ok")
  })
  await new Promise<void>((resolve) => server.listen(port, "127.0.0.1", () => resolve()))
  const abort = new AbortController()
  try {
    const rows = await prepared.records.rows("pair.replicas")
    const slotB = rows.find((row) => (row.value as { slot?: string }).slot === "b")
    const stored = new URL(replica.env.NESSA_DEPLOYMENT_DATABASE_URL ?? "")
    assert.equal((slotB?.value as { storePort?: number }).storePort, Number(stored.port))
    let done = false
    const pending = replica.ready(undefined as never, abort.signal).then(() => {
      done = true
    })
    await realTimer().sleep(150)
    assert.equal(done, false)
    writeFileSync(join(root, "replica-a.log"), "leading the deployment\n")
    writeFileSync(join(root, "replica-b.log"), "leading the deployment\n")
    await realTimer().sleep(80)
    assert.equal(done, false)
    writeFileSync(join(root, "replica-b.log"), "standing by\n")
    await pending
    assert.equal(done, true)
  } finally {
    abort.abort()
    await new Promise<void>((resolve) => server.close(() => resolve()))
    await prepared.dispose()
    rmSync(root, { recursive: true, force: true })
  }
})

test("preparing a deployment world without a Postgres URL is not reached", async () => {
  await assert.rejects(
    gateway.postgres({ host: {} }).prepare({
      worldId: "w",
      controlDir: join(tmpdir(), "nessa-eval-missing", "control"),
      build: "stress",
      run: () => ({ status: 0, stdout: "", stderr: "" }),
    }),
    (error: unknown) =>
      error instanceof NotReachedError && error.missing.includes("world.postgres"),
  )
})
