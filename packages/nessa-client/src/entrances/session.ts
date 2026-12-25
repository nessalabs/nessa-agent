import { NessaCredentialUnavailableError } from "../ports/credential-source.js"
import {
  ManagedSession,
  NessaSessionUnavailableError,
} from "../application/managed-session.js"
import { NessaClientConfig } from "../application/client-config.js"
import type { NessaClientConnectOptions } from "../application/options.js"
import { retryProductConnection } from "../application/connect-retry.js"
import {
  resolveConnectOptions,
  type ResolvedConnectOptions,
} from "../application/resolve-options.js"
import {
  runProductHandshake,
  waitForSessionChallenge,
} from "../application/product-connect-flow.js"
import { productMethodRules } from "../generated/product-method-rules.js"
import type { Requester } from "../ports/requester.js"
import { longestWait } from "../domain/method-waits.js"
import { sharedRefusals, type ProductMethods } from "../generated/product-methods.js"
import { checkedAnswer } from "../protocol/answer-rules.js"
import { checkedEvent } from "../protocol/product-shape.js"
import { Calls } from "../application/calls.js"
import { ConnectionFollows } from "../application/connection-follows.js"
import {
  ProductEvent,
  ProductMethod,
  type FollowsChanged,
  type FollowsEnded,
} from "../generated/product.js"
import type { ConnectionReady } from "../protocol/product-types.js"
import { attachmentUploadUrl } from "../application/attachment-upload.js"
import type { AttachmentUploadRequest } from "../ports/attachment-upload.js"
import { fetchAttachmentUpload } from "../transport/attachment-upload.js"
import { mcpResourceUrl } from "../application/mcp-resource-fetch.js"
import type { McpResourceRequest } from "../ports/mcp-resource-fetch.js"
import { fetchMcpResource } from "../transport/mcp-resource-fetch.js"
import { WireSession } from "../transport/wire-session.js"
import { systemClock } from "../transport/system-clock.js"
import { systemIds } from "../transport/system-ids.js"
import { WebSocketWire } from "../transport/web-socket-wire.js"
import { wait } from "../application/wait.js"

export const defaultUrl = "ws://127.0.0.1:7421"

type EstablishedSession = {
  wire: WireSession
  ready: ConnectionReady
  profile: "product"
  url: string
}

type PreparedAttempt = {
  session: EstablishedSession
  resolved: ResolvedConnectOptions
}

async function establishPreparedAttempt(
  options: NessaClientConnectOptions,
  signal?: AbortSignal,
): Promise<PreparedAttempt> {
  signal?.throwIfAborted()
  const located = await locateEndpoint(options)
  signal?.throwIfAborted()
  const resolved = resolveConnectOptions(await loadCredential(located), defaultUrl)
  return { session: await establishAttempt(resolved, signal), resolved }
}

async function establishAttempt(
  resolved: ResolvedConnectOptions,
  signal?: AbortSignal,
): Promise<EstablishedSession> {
  signal?.throwIfAborted()
  const socket = new WebSocketWire(new WebSocket(resolved.url), systemClock)
  const wire = new WireSession(socket, {
    clock: systemClock,
    newRunId: systemIds.runId,
    requestTimeoutMs: resolved.config.requestTimeoutMs,
  })

  // Subscribe before open so a fast challenge cannot race past the listener.
  const profile = resolved.profile
  const challengePromise = waitForSessionChallenge(wire, systemClock)
  // If open fails we close the socket (rejecting challengePromise). Attach a
  // no-op catch so that rejection cannot become an unhandled rejection before
  // we await it on the success path.
  challengePromise.catch(() => {})

  const opening = new AbortController()
  const abort = () => {
    opening.abort()
    wire.close()
  }
  signal?.addEventListener("abort", abort, { once: true })
  try {
    const [, challenge] = await Promise.all([
      socket.opened(opening.signal),
      challengePromise,
    ])
    const ready = await runProductHandshake(wire, resolved, challenge)
    signal?.throwIfAborted()
    if (wire.termination) throw wire.termination
    wire.endWhenSilent()
    return { wire, ready, profile, url: resolved.url }
  } catch (error) {
    wire.close()
    throw error
  } finally {
    signal?.removeEventListener("abort", abort)
    opening.abort()
  }
}

export async function establishManagedSession(options: NessaClientConnectOptions) {
  const config = options.config ?? new NessaClientConfig()
  const initial = await retryProductConnection(
    () => establishPreparedAttempt(options),
    {
      wait: (ms) => wait(systemClock, ms),
      random: Math.random,
    },
    config.retry,
  )
  const managed = new ManagedSession(
    initial.session,
    config,
    async (signal) => (await establishPreparedAttempt(options, signal)).session,
    {
      random: Math.random,
      wait: (ms, signal) => wait(systemClock, ms, signal),
    },
    options.pinGatewayIdentity ? initial.session.ready.gatewayId : undefined,
  )
  const requester: Requester<ProductMethods> = new Calls<ProductMethods>({
    connection: managed,
    clock: systemClock,
    ids: systemIds,
    rules: productMethodRules,
    sharedRefusals,
    timeoutMs: config.requestTimeoutMs,
    longestWait,
    readAnswer: checkedAnswer,
  })
  const follower = new ConnectionFollows({
    connection: managed,
    clock: systemClock,
    chance: Math.random,
    rules: productMethodRules,
    sharedRefusals,
    answerWithinMs: config.requestTimeoutMs,
    words: {
      changed: ProductEvent.FollowsChanged,
      ended: ProductEvent.FollowsEnded,
      stop: ProductMethod.FollowsStop,
    },
    readChanged: (payload) =>
      checkedEvent(ProductEvent.FollowsChanged, payload) as FollowsChanged,
    readEnded: (payload) =>
      checkedEvent(ProductEvent.FollowsEnded, payload) as FollowsEnded,
  })
  return {
    managed,
    follower,
    profile: initial.session.profile,
    newRequestId: systemIds.requestId,
    requester,
    requestTimeoutMs: config.requestTimeoutMs,
    // Uploads go to the gateway this session is connected to, and nowhere a
    // caller names later. `fetch` is looked up per request, so a runtime
    // without one fails at the upload, as a typed `unreachable`.
    upload: {
      put(request: AttachmentUploadRequest) {
        const url = managed.url
        if (!url) return Promise.reject(new NessaSessionUnavailableError())
        return fetchAttachmentUpload(attachmentUploadUrl(url), (target, init) =>
          globalThis.fetch(target, init),
        ).put(request)
      },
    },
    // An app's resources come from the same gateway, on the same terms.
    resources: {
      get(request: McpResourceRequest) {
        const url = managed.url
        if (!url) return Promise.reject(new NessaSessionUnavailableError())
        return fetchMcpResource(mcpResourceUrl(url), (target, init) =>
          globalThis.fetch(target, init),
        ).get(request)
      },
    },
    httpTimer: systemClock.after,
  }
}

async function locateEndpoint(
  options: NessaClientConnectOptions,
): Promise<NessaClientConnectOptions> {
  if (options.url !== undefined) return options
  const url = await options.endpointSource?.load({ stage: options.stage ?? "dev" })
  return url === undefined ? options : { ...options, url }
}

async function loadCredential(
  options: NessaClientConnectOptions,
): Promise<NessaClientConnectOptions> {
  if (options.auth !== undefined) return options
  const stage = options.stage ?? "dev"
  const url = options.url ?? (stage === "dev" ? defaultUrl : undefined)
  if (!url)
    throw new NessaCredentialUnavailableError(
      "An explicit gateway URL is required outside dev",
    )
  const source = options.credentialSource
  if (!source)
    throw new NessaCredentialUnavailableError(
      "This host must supply a trusted credential source",
    )
  return {
    ...options,
    auth: { credential: await source.load({ clientId: options.client.id, stage, url }) },
  }
}
