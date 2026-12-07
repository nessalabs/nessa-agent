#!/usr/bin/env node
/** Real gateway, @nessa/client, attachment route, and deterministic Claude ACP lifecycle. */
import assert from "node:assert/strict"
import { createHash, randomUUID } from "node:crypto"
import { spawn, spawnSync } from "node:child_process"
import {
  chmodSync,
  existsSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  realpathSync,
  rmSync,
  symlinkSync,
  writeFileSync,
} from "node:fs"
import { tmpdir } from "node:os"
import { dirname, join } from "node:path"
import { fileURLToPath } from "node:url"
import { WebSocket } from "ws"
import {
  asImageAttachment,
  permissionTargets,
  NessaClient,
  NessaClientConfig,
  NessaConversationMutationError,
} from "@nessa/client"
import { evidenceFor, readEvidence, waitFor } from "./conversation-smoke/evidence.mjs"
import { readWithReviews } from "./conversation-smoke/reviews.mjs"
import {
  collectCleanupFailures,
  createFixtureSupervisor,
  createLossyProxy,
  reservePort,
  startGateway,
  stopGateway,
} from "./conversation-smoke/runtime.mjs"
import { assertValidTinyPng, tinyPng } from "./conversation-smoke/tiny-png.mjs"

globalThis.WebSocket = WebSocket
const root = dirname(dirname(fileURLToPath(import.meta.url)))
const temporary = realpathSync(mkdtempSync(join(tmpdir(), "nessa-conversation-smoke-")))
const dataRoot = join(temporary, "data")
const workspace = join(temporary, "workspace")
const selectedWorkspace = join(temporary, "selected-workspace")
const ownerPath = join(temporary, "owner.token")
const evidencePath = join(workspace, "provider-evidence.jsonl")
const providerStatePath = join(workspace, "provider-state.json")
const fixturePath = join(root, "scripts/conversation-smoke/claude-acp-fixture.mjs")
const catalogPath = join(root, "crates/nessa-sdk/data/models.json")
const defaultBinary = join(
  root,
  process.platform === "win32" ? "target/debug/nessa.exe" : "target/debug/nessa",
)
// CI uses the binary copied beside this script. Isolated local validation names
// its worktree-owned build explicitly so a shared target cannot supply provenance.
const binary = process.env.NESSA_SMOKE_BINARY ?? defaultBinary
assert.ok(existsSync(binary), `gateway binary does not exist: ${binary}`)
const port = await reservePort()
const gatewayUrl = `ws://127.0.0.1:${port}`
const instance = "conversation-smoke"
const env = {
  ...process.env,
  NESSA_DATA_DIR: dataRoot,
  NESSA_INSTANCE: instance,
  NESSA_STAGE: "ci",
  NESSA_PORT: String(port),
  NESSA_HOST: "127.0.0.1",
}
const conversationId = randomUUID()
const sendRequestId = "request-send-answer"
const answerExecutionId = "execution-answer"
const steerExecutionId = "execution-steer"
const cancelExecutionId = "execution-cancel"
const clients = []
let proxy
let gateway
let fixtureSupervisor
let primaryFailure

const connect = async (url) => {
  const client = await NessaClient.connect({
    stage: "ci",
    url,
    role: "surface",
    surface: { kind: "panel", instance },
    client: { id: "conversation-smoke", version: "0.1.0", platform: "node" },
    profile: "product",
    auth: { credential: readFileSync(ownerPath, "utf8").trim() },
    config: new NessaClientConfig({
      reconnect: {
        enabled: true,
        maxAttempts: 10,
        initialDelayMs: 10,
        maxDelayMs: 100,
        jitter: false,
      },
      requestTimeoutMs: 10_000,
    }),
  })
  clients.push(client)
  return client
}

const viewWith = (client, accept, description) => {
  const operation = waitFor(
    () => readWithReviews(client, conversationId),
    accept,
    description,
    15_000,
  )
  return proxy ? proxy.guard(operation) : operation
}

try {
  mkdirSync(workspace)
  symlinkSync(
    workspace,
    selectedWorkspace,
    process.platform === "win32" ? "junction" : "dir",
  )
  fixtureSupervisor = await createFixtureSupervisor()
  const initialized = spawnSync(
    binary,
    ["auth", "init", "--local", "--owner-token-file", ownerPath],
    { cwd: root, env, encoding: "utf8" },
  )
  assert.equal(initialized.status, 0, initialized.stderr)
  assert.ok(!initialized.stdout.includes(readFileSync(ownerPath, "utf8").trim()))

  const configPath = join(dataRoot, "ci", "instances", instance, "config.json")
  writeFileSync(
    configPath,
    JSON.stringify({
      agents: {
        catalog: catalogPath,
        workspace: selectedWorkspace,
        mcpServers: [],
        selected: "claude",
        runtimes: {
          claude: {
            command: process.execPath,
            args: [
              fixturePath,
              "provider-evidence.jsonl",
              "provider-state.json",
              String(fixtureSupervisor.port),
              fixtureSupervisor.nonce,
            ],
            model: "claude-haiku-4-5-20251001",
            toolsEnabled: true,
            contextTokens: 100000,
            outputTokens: 4096,
          },
        },
      },
      session: {
        handshakeTimeoutMs: 1000,
        writeTimeoutMs: 1000,
        currentStateIntervalMs: 50,
      },
    }),
    { mode: 0o600 },
  )
  chmodSync(configPath, 0o600)

  gateway = startGateway(binary, root, env, port)
  await gateway.ready()
  if (process.env.NESSA_PHONE_FILE_CHECK) {
    const phone = spawn(
      process.env.NESSA_PHONE_FILE_CHECK,
      ["--files", `${gatewayUrl}/session`, ownerPath],
      {
        cwd: root,
        stdio: ["ignore", "inherit", "inherit"],
      },
    )
    await new Promise((resolve, reject) => {
      phone.once("error", reject)
      phone.once("exit", (code, signal) =>
        code === 0 ? resolve() : reject(new Error(`phone file check: ${code ?? signal}`)),
      )
    })
  }
  const setupClient = await connect(gatewayUrl)
  const authenticated = await setupClient.auth.session()
  assert.equal(authenticated.organizationId, setupClient.productSession.organizationId)

  assert.deepEqual(
    await setupClient.conversation.create({
      conversationId,
      requestId: "request-create",
      agent: "claude",
    }),
    { conversationId },
  )
  const ready = await viewWith(
    setupClient,
    (view) => view.capabilities.imageInput && view.capabilities.steer,
    "Claude image and steering capabilities",
  )
  assert.deepEqual(ready.runtime, {
    agent: "claude",
    model: "claude-haiku-4-5-20251001",
    modelName: "Claude Haiku 4.5",
    contextWindowTokens: 200000,
    reasoning: true,
    provider: "claude-acp",
    workspace,
  })

  const originalImage = tinyPng
  assertValidTinyPng(originalImage)
  const originalDigest = `sha256:${createHash("sha256").update(originalImage).digest("hex")}`
  const beginning = await setupClient.attachments.begin(
    conversationId,
    { digest: originalDigest, mimeType: "image/png", size: originalImage.length },
    { requestId: "request-attachment" },
  )
  assert.equal(beginning.state, "upload_required")
  const normalizedReference = await setupClient.attachments.upload(beginning.ticket, {
    mimeType: "image/png",
    bytes: new Blob([originalImage], { type: "image/png" }),
  })
  const imageReference = asImageAttachment(normalizedReference)
  assert.ok(imageReference, "normalized upload must produce a message image reference")
  assert.match(imageReference.digest, /^sha256:[0-9a-f]{64}$/)

  setupClient.close()
  proxy = await createLossyProxy(gatewayUrl, sendRequestId)
  const client = await connect(proxy.url)
  const connectionStates = []
  const stopObservingConnection = client.onConnectionStateChange((state) => {
    connectionStates.push(state.status)
  })
  let lostResponse
  try {
    await proxy.guard(
      client.conversation.submit(
        client.conversation.prepare(
          conversationId,
          `answer this fixture\nfixtureCorrelation:${answerExecutionId}`,
          [imageReference],
          [],
          { requestId: sendRequestId, executionId: answerExecutionId },
        ),
      ),
    )
    assert.fail("the proxy must drop the committed send response")
  } catch (error) {
    proxy.assertHealthy()
    assert.ok(error instanceof NessaConversationMutationError)
    assert.equal(error.requestId, sendRequestId)
    assert.equal(error.executionId, answerExecutionId)
    assert.equal(error.uncertain, true)
    lostResponse = error
  }
  assert.equal(proxy.evidence.droppedResponses, 1)
  await proxy.guard(
    waitFor(
      () => ({ current: client.connectionState, observed: [...connectionStates] }),
      ({ current, observed }) =>
        current.status === "connected" && observed.includes("reconnecting"),
      "automatic client reconnection",
    ),
  )
  stopObservingConnection()
  const promptEvidence = await proxy.guard(
    waitFor(
      () =>
        readEvidence(evidencePath).filter(
          (event) =>
            event.type === "prompt" && event.expectedExecutionId === answerExecutionId,
        ),
      (events) => events.length === 1,
      "one provider prompt after the lost response",
    ),
  )
  const [{ providerSessionId }] = promptEvidence
  assert.ok(promptEvidence[0].promptTypes.includes("image"))
  assert.equal(proxy.evidence.matchingSendFrames, 1, "reconnection must not replay send")

  const recovered = await proxy.guard(lostResponse.retry())
  assert.equal(recovered.requestId, sendRequestId)
  assert.equal(recovered.executionId, answerExecutionId)
  assert.equal(
    proxy.evidence.matchingSendFrames,
    2,
    "only the explicit retry sends again",
  )
  assert.equal(
    evidenceFor(
      readEvidence(evidencePath),
      "prompt",
      providerSessionId,
      answerExecutionId,
    ).length,
    1,
    "same-identity retry must not redispatch to the provider",
  )

  const permissionView = await viewWith(
    client,
    (view) =>
      view.permissions.some((permission) => permission.executionId === answerExecutionId),
    "permission for the original execution",
  )
  const permission = permissionView.permissions.find(
    (candidate) => candidate.executionId === answerExecutionId,
  )
  assert.ok(permission)
  const providerPermission = evidenceFor(
    readEvidence(evidencePath),
    "permission-request",
    providerSessionId,
    answerExecutionId,
  )
  assert.equal(providerPermission.length, 1)
  const [providerPermissionRequest] = providerPermission
  assert.equal(
    providerPermissionRequest.permissionRequestId,
    `review-${answerExecutionId}`,
  )
  assert.notEqual(
    permission.permissionId,
    providerPermissionRequest.permissionRequestId,
    "the gateway permission ID is distinct from the provider JSON-RPC request ID",
  )
  assert.equal(permission.toolId, providerPermissionRequest.toolCallId)
  assert.equal(permission.toolName, providerPermissionRequest.toolName)
  assert.deepEqual(
    JSON.parse(permission.argumentsJson),
    providerPermissionRequest.rawInput,
  )
  // The harness offered its own choices. An owner review of a named tool
  // also offers the project rule. Answering once still sends the harness id.
  assert.deepEqual(
    permission.options.map((option) => option.id),
    [
      ...providerPermissionRequest.options.map((option) => option.optionId),
      "nessa.remember.allow",
      "nessa.remember.deny",
    ],
  )

  const steered = await proxy.guard(
    client.conversation.submit(
      client.conversation.prepare(
        conversationId,
        `refine it\nfixtureCorrelation:${steerExecutionId}`,
        [],
        [],
        {
          ...{ requestId: "request-steer", executionId: steerExecutionId },
          mode: "steering",
        },
      ),
    ),
  )
  assert.equal(steered.executionId, steerExecutionId)
  assert.equal(
    steered.disposition,
    "queued",
    "a message sent while the agent waits on a review is the next prompt, not a steer (MIDTURN-002)",
  )
  assert.equal(
    evidenceFor(readEvidence(evidencePath), "steer", providerSessionId, steerExecutionId)
      .length,
    0,
    "nothing is steered into a turn that waits on a review",
  )

  const answered = await proxy.guard(
    client.conversation.answer(
      permissionTargets(permissionView).find(
        (target) =>
          target.executionId === answerExecutionId &&
          target.permissionId === permission.permissionId,
      ),
      "allow-once",
      { requestId: "request-answer" },
    ),
  )
  assert.equal(answered.applied, true)
  await viewWith(
    client,
    (view) =>
      view.messages.some(
        (message) =>
          message.executionId === answerExecutionId && message.status === "completed",
      ),
    "answered execution completion",
  )
  const steerRan = await viewWith(
    client,
    (view) =>
      view.messages.some(
        (message) =>
          message.executionId === steerExecutionId && message.status === "completed",
      ),
    "the message sent during the review runs as its own turn",
  )
  const steerMessage = steerRan.messages.find(
    (message) => message.executionId === steerExecutionId,
  )
  assert.equal(steerMessage?.steeringTarget, undefined)
  assert.equal(
    evidenceFor(readEvidence(evidencePath), "prompt", providerSessionId, steerExecutionId)
      .length,
    1,
  )
  const providerAnswers = evidenceFor(
    readEvidence(evidencePath),
    "permission-answer",
    providerSessionId,
    answerExecutionId,
  )
  assert.equal(providerAnswers.length, 1)
  assert.equal(
    providerAnswers[0].permissionRequestId,
    providerPermissionRequest.permissionRequestId,
  )
  assert.equal(providerAnswers[0].toolCallId, providerPermissionRequest.toolCallId)
  assert.equal(providerAnswers[0].optionId, "allow-once")

  client.close()
  proxy.assertHealthy()
  await proxy.close()
  proxy = undefined
  await stopGateway(gateway)
  gateway = startGateway(binary, root, env, port)
  await gateway.ready()
  const restarted = await connect(gatewayUrl)
  await restarted.conversation.create({
    conversationId,
    requestId: "request-reopen",
    agent: "claude",
  })
  const restored = await viewWith(
    restarted,
    (view) =>
      view.messages.some(
        (message) =>
          message.executionId === answerExecutionId && message.status === "completed",
      ),
    "persisted conversation after gateway restart",
  )
  assert.deepEqual(
    restored.messages.find((message) => message.executionId === answerExecutionId)
      ?.attachments,
    [imageReference],
  )
  assert.equal(
    restored.messages.filter((message) => message.executionId === answerExecutionId)
      .length,
    1,
  )
  // Restart creation publishes the durable view before provider attachment completes.
  // Observe the attachment boundary before checking provider resume evidence.
  await viewWith(
    restarted,
    (view) => view.lifecycle.phase === "attached",
    "provider attachment after gateway restart",
  )
  const resumes = evidenceFor(
    readEvidence(evidencePath),
    "session-resume",
    providerSessionId,
    undefined,
  )
  assert.equal(resumes.length, 1)
  assert.equal(
    evidenceFor(
      readEvidence(evidencePath),
      "prompt",
      providerSessionId,
      answerExecutionId,
    ).length,
    1,
  )

  const cancelReceipt = await restarted.conversation.submit(
    restarted.conversation.prepare(
      conversationId,
      `wait for close\nfixtureCorrelation:${cancelExecutionId}`,
      [],
      [],
      { requestId: "request-cancel-execution", executionId: cancelExecutionId },
    ),
  )
  assert.equal(cancelReceipt.executionId, cancelExecutionId)
  await viewWith(
    restarted,
    (view) =>
      view.messages.some(
        (message) =>
          message.executionId === cancelExecutionId && message.status === "running",
      ),
    "active execution before close",
  )
  await waitFor(
    () =>
      evidenceFor(
        readEvidence(evidencePath),
        "prompt",
        providerSessionId,
        cancelExecutionId,
      ),
    (events) => events.length === 1,
    "provider prompt before close cancellation",
  )
  assert.equal(
    evidenceFor(
      readEvidence(evidencePath),
      "cancel",
      providerSessionId,
      cancelExecutionId,
    ).length,
    0,
    "the execution is active before close causes cancellation",
  )
  const closed = await restarted.conversation.close(conversationId, {
    requestId: "request-close",
  })
  assert.equal(closed.applied, true)
  const terminal = await viewWith(
    restarted,
    (view) =>
      view.messages.some(
        (message) =>
          message.executionId === cancelExecutionId && message.status === "cancelled",
      ),
    "causal cancelled terminal after close",
  )
  assert.equal(
    terminal.messages.filter((message) => message.executionId === cancelExecutionId)
      .length,
    1,
  )
  assert.equal(
    evidenceFor(
      readEvidence(evidencePath),
      "cancel",
      providerSessionId,
      cancelExecutionId,
    ).length,
    1,
  )
  assert.equal(
    evidenceFor(
      readEvidence(evidencePath),
      "terminal",
      providerSessionId,
      cancelExecutionId,
    )[0]?.stopReason,
    "cancelled",
  )
  const resumedProcessId = resumes[0].processId
  await waitFor(
    () => ({
      ended: readEvidence(evidencePath).some(
        (event) => event.type === "process-end" && event.processId === resumedProcessId,
      ),
      connected: fixtureSupervisor.activeProcessIds().includes(resumedProcessId),
    }),
    ({ ended, connected }) => ended && !connected,
    "provider process cleanup after close",
  )
} catch (error) {
  const logs = gateway?.logs() ?? ""
  const secret = existsSync(ownerPath) ? readFileSync(ownerPath, "utf8").trim() : ""
  const redactedLogs = secret ? logs.replaceAll(secret, "[credential redacted]") : logs
  primaryFailure = new Error(
    `${error?.stack ?? error}\nGateway log tail:\n${redactedLogs}`,
    { cause: error },
  )
}

const cleanupFailures = await collectCleanupFailures([
  ...clients.map((client, index) => ({
    name: `client ${index + 1}`,
    run: () => client.close(),
  })),
  ...(proxy ? [{ name: "lossy proxy", run: () => proxy.close() }] : []),
  ...(fixtureSupervisor
    ? [{ name: "fixture supervisor", run: () => fixtureSupervisor.shutdown() }]
    : []),
  ...(gateway ? [{ name: "gateway", run: () => stopGateway(gateway) }] : []),
])
if (
  !cleanupFailures.some((failure) =>
    ["gateway", "fixture supervisor"].includes(failure.cleanupName),
  )
) {
  cleanupFailures.push(
    ...(await collectCleanupFailures([
      {
        name: "temporary data",
        run: () => rmSync(temporary, { recursive: true, force: true }),
      },
    ])),
  )
}

if (primaryFailure && cleanupFailures.length === 0) throw primaryFailure
if (primaryFailure || cleanupFailures.length > 0)
  throw new AggregateError(
    [...(primaryFailure ? [primaryFailure] : []), ...cleanupFailures],
    primaryFailure
      ? "conversation smoke and cleanup failed"
      : "conversation smoke cleanup failed",
  )
console.log("conversation smoke passed")
