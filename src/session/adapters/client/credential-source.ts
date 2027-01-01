import {
  hasNativeHost,
  loadAssignedGatewayEndpoint,
  loadAssignedSurfaceCredential,
} from "../../../host"
import { HostRefusalError } from "../../../host/startup-refusals"
import {
  isLoopbackWebSocketUrl,
  NessaCredentialUnavailableError,
  RetryableConnectError,
  type CredentialSource,
  type GatewayEndpointSource,
} from "@nessa/client/internal"
import { gatewayPort } from "../../../env/gateway-ports"

function worthAnotherTry(error: unknown): unknown {
  return error instanceof HostRefusalError && error.reason === "not-listening"
    ? new RetryableConnectError(error.message, undefined, { cause: error })
    : error
}

export function nativeGatewayEndpointSource(): GatewayEndpointSource | undefined {
  if (!hasNativeHost()) return undefined
  return {
    async load({ stage }) {
      const assigned = await loadAssignedGatewayEndpoint(stage).catch((error) => {
        throw worthAnotherTry(error)
      })
      return assigned ?? `ws://127.0.0.1:${gatewayPort(stage)}`
    },
  }
}

export function nativeCredentialSource(): CredentialSource | undefined {
  if (!hasNativeHost()) return undefined
  return {
    async load({ stage, url, clientId }) {
      if (clientId !== "nessa-panel" || !isLoopbackWebSocketUrl(url))
        throw new NessaCredentialUnavailableError(
          "The native chat credential is only available to the local chat surface",
        )
      return loadAssignedSurfaceCredential(stage, url).catch((error) => {
        throw worthAnotherTry(error)
      })
    },
  }
}
