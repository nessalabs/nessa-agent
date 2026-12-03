/** Real Rust gateway + NessaClient lifecycle, isolated in a temporary local data root. */
import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { spawn, spawnSync } from "node:child_process"
import { once } from "node:events"
import {
  existsSync,
  mkdtempSync,
  readFileSync,
  realpathSync,
  rmSync,
  statSync,
  writeFileSync,
} from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { request as httpRequest } from "node:http"
import { createServer } from "node:net"
import { setTimeout as sleep } from "node:timers/promises"
import { fileURLToPath } from "node:url"
import { WebSocket, WebSocketServer } from "ws"
import { cargoTargetDirectory } from "./cargo-target.mjs"
import {
  NessaClient,
  NessaClientConfig,
  NessaConnectionClosedError,
  NessaEndpointDiscoveryError,
  NessaMutationError,
  NessaRpcError,
} from "@nessa/client"
import { windowsPrivateFile } from "../packages/nessa-client/src/transport/windows-private-file.js"

globalThis.WebSocket = WebSocket
const root = fileURLToPath(new URL("../", import.meta.url))
const directory = realpathSync(mkdtempSync(join(tmpdir(), "nessa-auth-e2e-")))
const binary = join(
  cargoTargetDirectory(root),
  "debug",
  process.platform === "win32" ? "nessa.exe" : "nessa",
)
let port

// The vite proxy keeps the page's Host, and the gateway binds its cookie to
// that authority, so each request names the page's host as its own.
function browserPost(host, path, { origin = `http://${host}`, cookie, body } = {}) {
  return new Promise((done, fail) => {
    const sent = httpRequest(
      {
        host: "127.0.0.1",
        port,
        path: `/browser/${path}`,
        method: "POST",
        timeout: 5000,
        headers: {
          Host: host,
          Origin: origin,
          "X-Nessa-Browser": "1",
          "Content-Type": "application/json",
          ...(cookie ? { Cookie: cookie } : {}),
        },
      },
      (answer) => {
        answer.resume()
        answer.on("end", () =>
          done({
            status: answer.statusCode,
            setCookie: [answer.headers["set-cookie"] ?? []].flat().join(", "),
          }),
        )
      },
    )
    sent.on("timeout", () => sent.destroy(new Error(`browser ${path} timed out`)))
    sent.on("error", fail)
    sent.end(body === undefined ? undefined : JSON.stringify(body))
  })
}
do {
  const listener = createServer().listen(0, "127.0.0.1")
  await once(listener, "listening")
  port = listener.address().port
  await new Promise((resolve) => listener.close(resolve))
} while (`ws://127.0.0.1:${port}` === NessaClient.defaultUrl)
const env = {
  ...process.env,
  NESSA_DATA_DIR: join(directory, "data"),
  NESSA_INSTANCE: "e2e",
  NESSA_STAGE: "ci",
  NESSA_PORT: String(port),
  NESSA_HOST: "127.0.0.1",
}
process.env.NESSA_DATA_DIR = env.NESSA_DATA_DIR
process.env.NESSA_INSTANCE = env.NESSA_INSTANCE
const inheritedClientPort = process.env.NESSA_PORT
delete process.env.NESSA_PORT
const url = `ws://127.0.0.1:${port}`
let server
const clients = []
let logs = ""
const ownerPath = join(directory, "owner.token")
const options = {
  stage: "ci",
  url,
  role: "surface",
  surface: { kind: "cli", instance: "e2e" },
  client: { id: "e2e", version: "0.1.0", platform: "node" },
}
const connect = async (credential) => {
  const client = await NessaClient.connect({
    ...options,
    profile: "product",
    auth: { credential },
  })
  clients.push(client)
  return client
}
async function stop() {
  if (!server || server.exitCode !== null) return
  const exited = once(server, "exit")
  server.kill("SIGTERM")
  await exited
}
async function start() {
  server = spawn(binary, ["server"], {
    cwd: root,
    env,
    stdio: ["ignore", "pipe", "pipe"],
  })
  server.stdout.on("data", (bytes) => {
    logs += bytes.toString()
  })
  server.stderr.on("data", (bytes) => {
    logs += bytes.toString()
  })
  for (let attempt = 0; attempt < 100; attempt++) {
    if (server.exitCode !== null) throw new Error(`gateway startup failed: ${logs}`)
    try {
      if ((await fetch(`http://127.0.0.1:${port}/health`)).ok) return
    } catch {
      /* starting */
    }
    await sleep(50)
  }
  throw new Error("gateway startup timed out")
}
async function expectClose(client, action, expectedReason) {
  let off
  const closed = new Promise((resolve) => {
    off = client.onClose(resolve)
  })
  try {
    await action()
    const error = await Promise.race([
      closed,
      sleep(7000).then(() => {
        throw new Error("revoked/expired socket stayed open")
      }),
    ])
    assert.equal(error.closeReason, expectedReason)
    assert.equal(error.retryable, false)
    assert.equal(client.connectionState.status, "closed")
  } finally {
    off()
  }
}
try {
  const init = spawnSync(
    binary,
    ["auth", "init", "--local", "--owner-token-file", ownerPath],
    {
      env,
      encoding: "utf8",
    },
  )
  assert.equal(init.status, 0, init.stderr)
  const ownerSecret = readFileSync(ownerPath, "utf8").trim()
  if (process.platform !== "win32") assert.equal(statSync(ownerPath).mode & 0o777, 0o600)
  assert.ok(!init.stdout.includes(ownerSecret))
  const duplicatePath = join(directory, "duplicate-owner.token")
  const duplicateInit = spawnSync(
    binary,
    ["auth", "init", "--local", "--owner-token-file", duplicatePath],
    { env, encoding: "utf8" },
  )
  assert.notEqual(duplicateInit.status, 0)
  assert.equal(existsSync(duplicatePath), false)
  const overwrite = spawnSync(
    binary,
    ["auth", "init", "--local", "--owner-token-file", ownerPath],
    {
      env,
      encoding: "utf8",
    },
  )
  assert.notEqual(overwrite.status, 0)
  assert.equal(readFileSync(ownerPath, "utf8").trim(), ownerSecret)
  const configPath = join(env.NESSA_DATA_DIR, "ci", "instances", "e2e", "config.json")
  const writeConfig = async (config) => {
    const json = JSON.stringify(config)
    if (process.platform === "win32") {
      // This adapter deliberately writes once. Each offline fixture gets a new file.
      rmSync(configPath, { force: true })
      await windowsPrivateFile("reserve", configPath)
      await windowsPrivateFile("write", configPath, json)
    } else {
      writeFileSync(configPath, json, { mode: 0o600 })
    }
  }
  // Offline commands and serving use the same private file; invalid values never default.
  await writeConfig({ registry: { maxCredentials: 0 } })
  const invalidConfig = spawnSync(
    binary,
    [
      "auth",
      "recover-owner",
      "--local",
      "--owner-token-file",
      join(directory, "invalid-config.token"),
    ],
    { env, encoding: "utf8" },
  )
  assert.notEqual(invalidConfig.status, 0)
  assert.equal(existsSync(join(directory, "invalid-config.token")), false)
  await writeConfig({
    registry: { maxCredentials: 2000, maxRegistryBytes: 8388608 },
    session: {
      handshakeTimeoutMs: 1000,
      writeTimeoutMs: 500,
      currentStateIntervalMs: 100,
    },
  })
  await start()
  assert.equal((await fetch(`http://127.0.0.1:${port}/`)).status, 404)
  const idle = new WebSocket(`${url}/session`)
  const idleClosed = once(idle, "close")
  const deadlineStart = Date.now()
  const [idleCode, idleReason] = await idleClosed
  assert.equal(JSON.parse(idleReason.toString()).code, "handshake_timeout")
  assert.equal(idleCode, 4006)
  assert.ok(
    Date.now() - deadlineStart < 3000,
    "file-configured handshake deadline was not applied",
  )
  const locked = spawnSync(
    binary,
    [
      "auth",
      "recover-owner",
      "--local",
      "--owner-token-file",
      join(directory, "blocked.token"),
    ],
    { env, encoding: "utf8" },
  )
  assert.notEqual(locked.status, 0)
  const owner = await connect(ownerSecret)
  assert.deepEqual(await owner.auth.session(), owner.productSession)
  const identity = owner.productSession
  assert.equal(identity.expiresAt, null)

  // Exercise the browser proxy's loopback upstream, including route isolation.
  // Real-browser TLS/cookie handling is separate from this gateway contract test.
  for (const browserOrigin of ["https://127.0.0.1:1443", "http://127.0.0.1:1420"]) {
    const browserHost = new URL(browserOrigin).host
    const browserRequest = (path, cookie, token, origin = browserOrigin) =>
      browserPost(browserHost, path, {
        origin,
        cookie,
        body: token === undefined ? undefined : { token },
      })
    assert.equal((await browserRequest("login", undefined, "invalid")).status, 401)
    const browserLogin = await browserRequest("login", undefined, ownerSecret)
    assert.equal(browserLogin.status, 204)
    const setCookie = browserLogin.setCookie
    for (const flag of ["HttpOnly", "SameSite=Strict", "Path=/"])
      assert.ok(setCookie.includes(flag))
    assert.equal(setCookie.includes("Secure"), browserOrigin.startsWith("https:"))
    assert.ok(!setCookie.includes(ownerSecret))
    const browserCookie = setCookie.split(";")[0]
    assert.equal((await browserRequest("check", browserCookie)).status, 204)
    assert.equal(
      (await browserRequest("check", browserCookie, undefined, "https://localhost:1443"))
        .status,
      403,
    )
    async function browserHandshake(path) {
      const socket = new WebSocket(`${url}${path}`, {
        headers: { Host: browserHost, Origin: browserOrigin, Cookie: browserCookie },
        handshakeTimeout: 5000,
      })
      const closed = once(socket, "close")
      const [challenge] = await once(socket, "message")
      const response = once(socket, "message")
      socket.send(
        JSON.stringify({
          type: "req",
          id: "browser-auth",
          method: "session.authenticate",
          params: {
            minVersion: 1,
            maxVersion: 1,
            nonce: JSON.parse(challenge.toString()).payload.nonce,
            credential: "",
            client: { id: "browser-smoke" },
            surface: { kind: "web", instance: "browser-smoke" },
          },
        }),
      )
      const [message] = await response
      return { socket, closed, response: JSON.parse(message.toString()) }
    }
    const nativeCookie = await browserHandshake("/session")
    assert.equal(nativeCookie.response.error.code, "unauthorized")
    await nativeCookie.closed
    const browserSocket = await browserHandshake("/browser/session")
    assert.equal(browserSocket.response.ok, true)
    assert.equal(browserSocket.response.payload.principalId, identity.principalId)
    const browserHealth = once(browserSocket.socket, "message")
    browserSocket.socket.send(
      JSON.stringify({
        type: "req",
        id: "browser-health",
        method: "server.health",
        params: {},
      }),
    )
    assert.equal(JSON.parse((await browserHealth)[0].toString()).ok, true)
    assert.equal((await browserRequest("logout", browserCookie)).status, 204)
    await Promise.race([
      browserSocket.closed,
      sleep(5000).then(() => {
        throw new Error("browser socket survived logout")
      }),
    ])
    assert.equal((await browserRequest("check", browserCookie)).status, 401)
    assert.equal((await owner.server.health()).ok, true)
  }
  const discoveredOptions = { ...options }
  delete discoveredOptions.url
  assert.equal(Object.hasOwn(discoveredOptions, "url"), false)
  assert.equal(discoveredOptions.stage, "ci")
  assert.equal(process.env.NESSA_PORT, undefined)
  assert.notEqual(url, NessaClient.defaultUrl)
  const endpointPath = join(
    env.NESSA_DATA_DIR,
    "ci",
    "instances",
    env.NESSA_INSTANCE,
    "logs",
    "gateway-endpoint.json",
  )
  const publishedEndpoint = readFileSync(endpointPath, "utf8")
  const endpointRecord = JSON.parse(publishedEndpoint)
  assert.equal(endpointRecord.webSocketUrl, url)
  const panelCredentialPath = join(
    env.NESSA_DATA_DIR,
    "ci",
    "instances",
    env.NESSA_INSTANCE,
    "auth",
    "surfaces",
    "nessa-panel.token",
  )
  const panelSecret = readFileSync(panelCredentialPath, "utf8").trim()
  const chat = await NessaClient.connect({
    ...discoveredOptions,
    profile: "product",
    client: { ...options.client, id: "nessa-panel" },
  })
  clients.push(chat)
  assert.equal(chat.productSession.expiresAt, null)
  assert.notEqual(chat.productSession.credentialId, identity.credentialId)
  assert.notEqual(chat.productSession.principalId, identity.principalId)
  assert.equal((await chat.server.health()).ok, true)

  const endpointMode =
    process.platform === "win32" ? undefined : statSync(endpointPath).mode & 0o777
  const staleEndpointInstance =
    endpointRecord.endpointInstance === "38baa4b2-bd37-45fa-aeda-d7b04059da21"
      ? "5485b918-1eeb-4a4a-ad1d-9fdc70dfa231"
      : "38baa4b2-bd37-45fa-aeda-d7b04059da21"
  assert.notEqual(staleEndpointInstance, endpointRecord.endpointInstance)
  const RealWebSocket = globalThis.WebSocket
  const realFetch = globalThis.fetch
  let completedHealth
  let credentialReads = 0
  let healthRequests = 0
  let socketAdmissions = 0
  try {
    writeFileSync(
      endpointPath,
      JSON.stringify({ ...endpointRecord, endpointInstance: staleEndpointInstance }),
      { mode: endpointMode },
    )
    globalThis.fetch = async (input, init) => {
      const response = await realFetch(input, init)
      if (String(input) === `http://127.0.0.1:${port}/health`) {
        healthRequests += 1
        completedHealth = {
          status: response.status,
          endpointInstance: response.headers.get("x-nessa-endpoint-instance"),
          endpointProcessId: response.headers.get("x-nessa-endpoint-process-id"),
          runtimeFingerprint: response.headers.get("x-nessa-runtime-fingerprint"),
          serviceGeneration: response.headers.get("x-nessa-service-generation"),
          runtimeInstance: response.headers.get("x-nessa-runtime-instance"),
          runtimeProcessId: response.headers.get("x-nessa-process-id"),
        }
      }
      return response
    }
    globalThis.WebSocket = new Proxy(RealWebSocket, {
      construct(target, argumentsList, newTarget) {
        socketAdmissions += 1
        return Reflect.construct(target, argumentsList, newTarget)
      },
    })
    await assert.rejects(
      async () => {
        const unexpected = await NessaClient.connect({
          ...discoveredOptions,
          profile: "product",
          client: { ...options.client, id: "stale-endpoint-probe" },
          credentialSource: {
            async load() {
              credentialReads += 1
              return ownerSecret
            },
          },
          config: new NessaClientConfig({
            retry: { maxAttempts: 1 },
            reconnect: { enabled: false, maxAttempts: 1 },
            requestTimeoutMs: 2_000,
          }),
        })
        unexpected.close()
      },
      (error) => error instanceof NessaEndpointDiscoveryError,
    )
    assert.equal(healthRequests, 1)
    assert.deepEqual(completedHealth, {
      status: 200,
      endpointInstance: endpointRecord.endpointInstance,
      endpointProcessId: String(endpointRecord.processId),
      runtimeFingerprint: endpointRecord.runtimeFingerprint ?? null,
      serviceGeneration: endpointRecord.serviceGeneration ?? null,
      runtimeInstance: endpointRecord.runtimeInstance ?? null,
      runtimeProcessId:
        endpointRecord.runtimeProcessId === undefined
          ? null
          : String(endpointRecord.runtimeProcessId),
    })
    assert.notEqual(completedHealth.endpointInstance, staleEndpointInstance)
    assert.equal(credentialReads, 0)
    assert.equal(socketAdmissions, 0)
  } finally {
    globalThis.fetch = realFetch
    globalThis.WebSocket = RealWebSocket
    writeFileSync(endpointPath, publishedEndpoint, { mode: endpointMode })
  }
  assert.equal(readFileSync(endpointPath, "utf8"), publishedEndpoint)
  if (endpointMode !== undefined)
    assert.equal(statSync(endpointPath).mode & 0o777, endpointMode)
  // This smoke server is configured with no conversations at all, which is its
  // own answer and not "the agent you asked for is missing".
  await assert.rejects(
    chat.conversation.read(randomUUID()),
    (error) => error.code === "conversations_not_configured",
  )
  assert.ok((await chat.credentials.list()).credentials.length >= 2)
  const request = {
    requestId: "reader-issue",
    principal: { id: "reader", kind: "integration" },
    membership: {
      id: "reader-membership",
      principalId: "reader",
      organizationId: identity.organizationId,
      role: "member",
      state: "active",
    },
    expiresAt: Math.floor(Date.now() / 1000) + 3600,
    grants: [
      {
        action: "server.read",
        resource: { organizationId: identity.organizationId, id: identity.gatewayId },
      },
    ],
  }
  const issued = await owner.credentials.issue(request)
  assert.ok("secret" in issued)
  const retry = await owner.credentials.issue(request)
  assert.equal(retry.credential.id, issued.credential.id)
  assert.equal(retry.secretUnavailable, true)
  assert.ok(!("secret" in retry))
  await assert.rejects(
    owner.credentials.issue({ ...request, expiresAt: request.expiresAt + 1 }),
    (error) =>
      error instanceof NessaMutationError &&
      error.cause instanceof NessaRpcError &&
      error.cause.code === "credential_conflict",
  )
  await assert.rejects(
    owner.credentials.issue({ ...request, requestId: "empty-grants", grants: [] }),
    (error) =>
      error instanceof NessaMutationError &&
      error.cause instanceof NessaRpcError &&
      error.cause.code === "invalid_request",
  )
  await assert.rejects(
    owner.credentials.revoke("missing-credential", "missing-revoke"),
    (error) =>
      error instanceof NessaMutationError &&
      error.cause instanceof NessaRpcError &&
      error.cause.code === "credential_not_found",
  )
  await assert.rejects(
    owner.credentials.issue({
      ...request,
      requestId: "reject-admin-membership",
      membership: { ...request.membership, role: "admin" },
    }),
  )
  await assert.rejects(
    owner.credentials.issue({
      ...request,
      requestId: "reject-admin-grant",
      grants: [{ ...request.grants[0], action: "credential.manage" }],
    }),
  )
  const permanent = await owner.credentials.issue({
    ...request,
    requestId: "non-expiring",
    expiresAt: undefined,
  })
  assert.equal(permanent.credential.expiresAt, null)
  const permanentClient = await connect(permanent.secret)
  assert.equal(permanentClient.productSession.expiresAt, null)
  const longer = await owner.credentials.issue({
    ...request,
    requestId: "longer-than-month",
    expiresAt: Math.floor(Date.now() / 1000) + 365 * 24 * 60 * 60,
  })
  assert.ok(
    longer.credential.expiresAt > Math.floor(Date.now() / 1000) + 30 * 24 * 60 * 60,
  )
  const reader = await connect(issued.secret)
  const sharedPeer = await connect(issued.secret)
  const busy = await connect(issued.secret)
  const pending = Promise.allSettled(
    Array.from({ length: 1000 }, () => busy.server.health()),
  )
  busy.close()
  const settled = await pending
  assert.equal(settled.length, 1000)
  assert.ok(settled.every((result) => result.status === "rejected"))
  // Closing one connection does not revoke its credential or close its peers.
  assert.equal(sharedPeer.connectionState.status, "connected")
  assert.equal((await sharedPeer.server.health()).ok, true)
  assert.equal((await owner.server.health()).ok, true)
  assert.equal((await permanentClient.server.health()).ok, true)
  assert.equal((await reader.server.health()).ok, true)
  await assert.rejects(
    reader.conversation.read(randomUUID()),
    (error) => error.code === "forbidden",
  )
  await assert.rejects(
    reader.credentials.list(),
    (error) => error instanceof NessaRpcError && error.code === "forbidden",
  )
  for (const operation of [
    () => reader.credentials.issue({ ...request, requestId: "denied-issue" }),
    () => reader.credentials.revoke(issued.credential.id, "denied-revoke"),
  ]) {
    await assert.rejects(
      operation(),
      (error) =>
        error instanceof NessaMutationError &&
        error.cause instanceof NessaRpcError &&
        error.cause.code === "forbidden",
    )
  }
  const restrictions = await reader.auth.session()
  assert.equal(restrictions.credentialId, issued.credential.id)
  assert.deepEqual(restrictions.grants, issued.credential.grants)
  await assert.rejects(connect(`${issued.secret}invalid`))
  const listed = await owner.credentials.list()
  assert.equal(listed.credentials.length, 5)
  assert.ok(!JSON.stringify(listed).includes(issued.secret))

  // Credentials are required; arbitrary strings cannot authenticate.
  await assert.rejects(
    NessaClient.connect({
      ...options,
      auth: { credential: "" },
    }),
  )
  await assert.rejects(
    connect("invalid-credential"),
    (error) => error instanceof NessaRpcError && error.code === "unauthorized",
  )

  // Pre-auth RPCs cannot reach handlers.
  for (const path of ["/session"]) {
    const socket = new WebSocket(`${url}${path}`)
    const challengePromise = once(socket, "message")
    await once(socket, "open")
    const [challenge] = await challengePromise
    assert.equal(JSON.parse(challenge.toString()).event, "session.challenge")
    const response = once(socket, "message")
    socket.send(
      JSON.stringify({ type: "req", id: "preauth", method: "server.health", params: {} }),
    )
    const [denied] = await response
    assert.equal(JSON.parse(denied.toString()).error.code, "authentication_required")
    socket.close()
  }

  await Promise.all([
    expectClose(sharedPeer, async () => {}, "credential_revoked"),
    expectClose(
      reader,
      () => owner.credentials.revoke(issued.credential.id, "revoke-reader"),
      "credential_revoked",
    ),
  ])
  // Revocation affects every connection using that credential, not other tokens.
  assert.equal((await owner.server.health()).ok, true)
  assert.equal((await permanentClient.server.health()).ok, true)
  await stop()
  await start()
  await assert.rejects(connect(issued.secret))
  const restartedOwner = await connect(ownerSecret)
  assert.equal(restartedOwner.productSession.organizationId, identity.organizationId)
  // Exercise the administrative executable through the same SDK, including protected delivery.
  const cli = (...args) =>
    spawnSync(
      process.execPath,
      [
        "--import",
        "tsx",
        "scripts/nessa-auth.mjs",
        ...args,
        "--url",
        url,
        "--credential-file",
        ownerPath,
      ],
      { cwd: root, encoding: "utf8" },
    )
  const cliList = cli("list")
  assert.equal(cliList.status, 0, cliList.stderr)
  assert.equal(JSON.parse(cliList.stdout).credentials.length, 5)
  const inputPath = join(directory, "issue.json")
  const cliTokenPath = join(directory, "cli-reader.token")
  writeFileSync(inputPath, JSON.stringify({ ...request, requestId: "cli-reader" }))
  const cliIssued = cli("issue", "--input", inputPath, "--out", cliTokenPath)
  assert.equal(cliIssued.status, 0, cliIssued.stderr)
  const cliMetadata = JSON.parse(cliIssued.stdout).credential
  const cliSecret = readFileSync(cliTokenPath, "utf8").trim()
  if (process.platform !== "win32")
    assert.equal(statSync(cliTokenPath).mode & 0o777, 0o600)
  assert.ok(!cliIssued.stdout.includes(cliSecret))
  const cliReader = await connect(cliSecret)
  await expectClose(
    cliReader,
    async () => {
      const revoked = cli("revoke", cliMetadata.id)
      assert.equal(revoked.status, 0, revoked.stderr)
    },
    "credential_revoked",
  )
  const expiring = await restartedOwner.credentials.issue({
    ...request,
    requestId: "short-lived",
    expiresAt: Math.floor(Date.now() / 1000) + 3,
  })
  const shortClient = await connect(expiring.secret)
  await expectClose(shortClient, async () => {}, "credential_expired")
  // Drop a committed issuance response at a real transport boundary. The SDK
  // must retain its generated mutation ID, never replay, and retry after restart
  // must resolve the durable receipt without delivering another secret.
  const proxy = new WebSocketServer({ host: "127.0.0.1", port: 0 })
  await once(proxy, "listening")
  let issueFrames = 0
  let committedId
  proxy.on("connection", (downstream) => {
    const upstream = new WebSocket(`${url}/session`)
    let issueWireId
    downstream.on("message", (bytes, binary) => {
      const frame = JSON.parse(bytes.toString())
      if (frame.method === "credential.issue") {
        issueFrames++
        issueWireId = frame.id
      }
      upstream.send(bytes, { binary })
    })
    upstream.on("message", (bytes, binary) => {
      const frame = JSON.parse(bytes.toString())
      if (issueWireId && frame.id === issueWireId) {
        assert.ok(frame.payload.secret)
        committedId = frame.payload.credential.id
        downstream.close(1011)
        upstream.close()
      } else if (downstream.readyState === WebSocket.OPEN) {
        downstream.send(bytes, { binary })
      }
    })
    downstream.on("close", () => upstream.close())
    upstream.on("error", () => downstream.close(1011))
  })
  let lostFailure
  const lostRequest = { ...request, requestId: undefined }
  try {
    const lossy = await NessaClient.connect({
      ...options,
      url: `ws://127.0.0.1:${proxy.address().port}`,
      profile: "product",
      auth: { credential: ownerSecret },
    })
    clients.push(lossy)
    try {
      await lossy.credentials.issue(lostRequest)
      assert.fail("committed response should have been lost")
    } catch (error) {
      assert.ok(error instanceof NessaMutationError)
      assert.ok(error.requestId)
      lostFailure = error
    }
    await sleep(250)
    assert.equal(issueFrames, 1, "SDK automatically replayed an uncertain mutation")
    lossy.close()
  } finally {
    for (const socket of proxy.clients) socket.terminate()
    await new Promise((resolve) => proxy.close(resolve))
  }
  await stop()
  await start()
  const retryOwner = await connect(ownerSecret)
  const beforeRetry = (await retryOwner.credentials.list()).credentials.length
  const resolved = await retryOwner.credentials.issue({
    ...lostRequest,
    requestId: lostFailure.requestId,
  })
  assert.equal(resolved.credential.id, committedId)
  assert.equal(resolved.secretUnavailable, true)
  assert.ok(!("secret" in resolved))
  assert.equal((await retryOwner.credentials.list()).credentials.length, beforeRetry)
  const revokedLost = await retryOwner.credentials.revoke(committedId, "revoke-lost")
  assert.deepEqual(
    await retryOwner.credentials.revoke(committedId, "revoke-lost"),
    revokedLost,
  )
  const registryPath = join(directory, "data/ci/instances/e2e/auth/credentials.v1.json")
  const registry = readFileSync(registryPath, "utf8")
  for (const secret of [ownerSecret, panelSecret, issued.secret, expiring.secret]) {
    assert.ok(!registry.includes(secret))
    assert.ok(!logs.includes(secret))
  }
  await stop()
  const recoveredPath = join(directory, "recovered.token")
  const recovery = spawnSync(
    binary,
    ["auth", "recover-owner", "--local", "--owner-token-file", recoveredPath],
    { env, encoding: "utf8" },
  )
  assert.equal(recovery.status, 0, recovery.stderr)
  await start()
  await assert.rejects(connect(ownerSecret))
  let recovered = await connect(readFileSync(recoveredPath, "utf8").trim())
  assert.equal(recovered.productSession.organizationId, identity.organizationId)
  assert.equal((await recovered.server.health()).ok, true)
  // The public executable is also an authenticated client surface.
  const doctor = spawnSync(binary, ["doctor", "--credential-file", recoveredPath], {
    env,
    encoding: "utf8",
  })
  assert.equal(doctor.status, 0, doctor.stderr)
  assert.equal(JSON.parse(doctor.stdout).healthy, true)
  const missingDoctor = spawnSync(
    binary,
    ["doctor", "--credential-file", join(directory, "missing.token")],
    { env, encoding: "utf8" },
  )
  assert.notEqual(missingDoctor.status, 0)
  assert.equal(JSON.parse(missingDoctor.stdout).authenticated, false)
  const tokenCommand = spawnSync(
    binary,
    ["auth", "token", "--credential-file", recoveredPath],
    { env, encoding: "utf8" },
  )
  assert.equal(tokenCommand.status, 0, tokenCommand.stderr)
  const browserToken = tokenCommand.stdout.trim()
  assert.ok(browserToken.length > 20)
  assert.ok(!tokenCommand.stderr.includes(browserToken))
  const browserClient = await connect(browserToken)
  const browserCredentialId = browserClient.productSession.credentialId
  assert.deepEqual(browserClient.productSession.grants.map((g) => g.action).sort(), [
    "conversation.write",
    "server.read",
  ])
  assert.notEqual(
    browserClient.productSession.principalId,
    recovered.productSession.principalId,
  )
  assert.equal(browserClient.productSession.expiresAt, null)
  const browserTokenFile = join(directory, "cli-browser.token")
  if (process.platform === "win32") {
    await windowsPrivateFile("reserve", browserTokenFile)
    await windowsPrivateFile("write", browserTokenFile, browserToken)
  } else writeFileSync(browserTokenFile, browserToken, { mode: 0o600 })
  const deniedToken = spawnSync(
    binary,
    ["auth", "token", "--credential-file", browserTokenFile],
    { env, encoding: "utf8" },
  )
  assert.notEqual(deniedToken.status, 0)
  assert.equal(deniedToken.stdout, "")
  assert.ok(!deniedToken.stderr.includes(browserToken))
  const browserSignIn = await browserPost("127.0.0.1:1420", "login", {
    body: { token: browserToken },
  })
  assert.equal(browserSignIn.status, 204)
  const persistedCookie = browserSignIn.setCookie.split(";")[0]
  await stop()
  await start()
  const restoredBrowser = await browserPost("127.0.0.1:1420", "check", {
    cookie: persistedCookie,
  })
  assert.equal(restoredBrowser.status, 204)
  assert.ok(restoredBrowser.setCookie.includes("Max-Age="))
  recovered = await connect(readFileSync(recoveredPath, "utf8").trim())

  await recovered.credentials.revoke(browserCredentialId, "cli-token-revoke")
  await assert.rejects(connect(browserToken))
  const revokedBrowser = await browserPost("127.0.0.1:1420", "check", {
    cookie: persistedCookie,
  })
  assert.equal(revokedBrowser.status, 401)
  const ttlCommand = spawnSync(
    binary,
    ["auth", "token", "--ttl", "12h", "--credential-file", recoveredPath],
    { env, encoding: "utf8" },
  )
  assert.equal(ttlCommand.status, 0, ttlCommand.stderr)
  const ttlClient = await connect(ttlCommand.stdout.trim())
  assert.ok(ttlClient.productSession.expiresAt > Math.floor(Date.now() / 1000) + 43000)
  assert.ok(ttlClient.productSession.expiresAt <= Math.floor(Date.now() / 1000) + 43200)

  const cloud = spawnSync(binary, ["auth", "init", "--cloud"], { env, encoding: "utf8" })
  assert.notEqual(cloud.status, 0)
  const defaultInit = spawnSync(binary, ["auth", "init", "--local"], {
    env: { ...env, NESSA_INSTANCE: "cli-default" },
    encoding: "utf8",
  })
  assert.equal(defaultInit.status, 0, defaultInit.stderr)
  assert.ok(
    existsSync(
      join(
        env.NESSA_DATA_DIR,
        "ci",
        "instances",
        "cli-default",
        "auth",
        "surfaces",
        "nessa-cli.token",
      ),
    ),
  )
  await expectClose(
    recovered,
    async () => {
      // Self-revocation races its own acknowledgement: the gateway answers the
      // mutation and closes the socket it just revoked, and either order is
      // correct. Accept the answer when it arrives first and the matching close
      // when it does; anything else is a real failure. The close itself is still
      // asserted by expectClose.
      try {
        const revoked = await recovered.credentials.revoke(
          recovered.productSession.credentialId,
          "revoke-self",
        )
        assert.equal(revoked.credentialId, recovered.productSession.credentialId)
      } catch (error) {
        assert.ok(
          error instanceof NessaMutationError &&
            error.requestId === "revoke-self" &&
            error.cause instanceof NessaConnectionClosedError &&
            error.cause.closeReason === "credential_revoked" &&
            error.cause.retryable === false,
          `self-revocation must be acknowledged or closed by its own revocation: ${error}`,
        )
      }
    },
    "credential_revoked",
  )
  console.log(
    "auth e2e passed: published endpoint discovery, stale identity refusal before credentials, bootstrap, issue/retry, isolation, denial, idle revocation/expiry, restart, recovery, session isolation, shared-credential revocation, self-revocation acknowledgement, unauthenticated bypass rejection, typed administration denial, identity/restriction snapshots, lost issuance response and durable explicit retry",
  )
} finally {
  for (const client of clients) client.close()
  await stop()
  rmSync(directory, { recursive: true, force: true })
  if (inheritedClientPort === undefined) delete process.env.NESSA_PORT
  else process.env.NESSA_PORT = inheritedClientPort
}
