import {
  CallFailed,
  endedCall,
  NessaClient,
  RetryableConnectError,
  type ServerHealthResult,
  type ProductSessionReady,
  type CredentialSource,
  type GatewayEndpointSource,
  type Stage,
  type SurfaceKind,
} from "@nessa/client/internal"

import { host } from "../../../host"

export type EstablishedDevSession = {
  client: NessaClient
  hello: ProductSessionReady
  health: ServerHealthResult
}

/** Thrown when connect succeeded but a post-connect probe failed. */
export class SessionHealthError extends Error {
  readonly cause: unknown

  constructor(message: string, cause?: unknown) {
    super(message)
    this.name = "SessionHealthError"
    this.cause = cause
  }
}

/**
 * What a failed session attempt failed on: the health probe's own failure
 * when connecting succeeded and the probe did not (`SessionHealthError`), and
 * otherwise the failure itself. The one place the probe's wrapper is opened,
 * for every rule that asks why an attempt failed.
 */
export function attemptFailure(error: unknown): unknown {
  const failure = error instanceof SessionHealthError ? error.cause : error
  if (!endedCall(failure)) return failure
  if (failure.cause !== undefined) return failure.cause
  return failure instanceof CallFailed
    ? new RetryableConnectError(failure.message, failure.runId)
    : failure
}

export type ConnectDevSessionDeps = {
  connect?: typeof NessaClient.connect
  credentialSource?: CredentialSource
  endpointSource?: GatewayEndpointSource
  stage?: Stage
  clientId?: string
  /** Which surface this is, for the gateway's record; the panel when not said. */
  surfaceKind?: SurfaceKind
  browserUrl?: string
  gatewayBaseUrl?: string
}

function gatewaySessionUrl(baseUrl: string): string {
  const url = new URL(baseUrl)
  url.protocol = url.protocol === "https:" ? "wss:" : "ws:"
  return url.origin
}

/** Authenticate the chat surface and verify authorized gateway health. */
export async function connectDevSession(
  deps: ConnectDevSessionDeps = {},
): Promise<EstablishedDevSession> {
  const connect = deps.connect ?? NessaClient.connect.bind(NessaClient)
  const stage = deps.stage ?? "dev"
  const client = await connect({
    profile: "product",
    stage,
    ...(deps.browserUrl
      ? { url: deps.browserUrl, auth: { browserCookie: true as const } }
      : deps.gatewayBaseUrl
        ? { url: gatewaySessionUrl(deps.gatewayBaseUrl) }
        : { endpointSource: deps.endpointSource }),
    credentialSource: deps.credentialSource,
    role: "surface",
    surface: { kind: deps.surfaceKind ?? "panel", instance: crypto.randomUUID() },
    client: {
      id: deps.clientId ?? "nessa-panel",
      version: "0.1.0",
      platform: host.kind,
    },
  })
  try {
    const health =
      (await client.calls.connection.getGatewayHealth()) as ServerHealthResult
    return { client, hello: client.productSession, health }
  } catch (error) {
    client.close()
    const failure = attemptFailure(error)
    throw new SessionHealthError(
      failure instanceof Error ? failure.message : "Session probe failed",
      error,
    )
  }
}

export function connectAppSession(
  credential: string,
  deps: Pick<
    ConnectDevSessionDeps,
    "connect" | "endpointSource" | "stage" | "gatewayBaseUrl"
  > = {},
): Promise<NessaClient> {
  const connect = deps.connect ?? NessaClient.connect.bind(NessaClient)
  return connect({
    profile: "product",
    stage: deps.stage ?? "dev",
    ...(deps.gatewayBaseUrl
      ? { url: gatewaySessionUrl(deps.gatewayBaseUrl) }
      : { endpointSource: deps.endpointSource }),
    auth: { credential },
    role: "surface",
    surface: { kind: "desktop", instance: crypto.randomUUID() },
    client: { id: "nessa-app-bridge", version: "0.1.0", platform: host.kind },
  })
}
