import type {
  CredentialSource,
  GatewayEndpointSource,
  connectWindow,
  WindowClient,
} from "@nessa/client/internal"
import type { Environment } from "../../env/environment"
import {
  connectAppSession,
  connectDevSession,
  nativeCredentialSource,
  nativeGatewayEndpointSource,
} from "../../session"

export function hostGateway(
  environment: Pick<Environment, "stage" | "gatewayBaseUrlOverride">,
  dependencies: {
    /** The client's own connect; tests pass theirs. */
    readonly connect?: typeof connectWindow
    readonly credentialSource?: CredentialSource
    readonly endpointSource?: GatewayEndpointSource
  } = {},
): () => Promise<WindowClient> {
  const credentialSource = dependencies.credentialSource ?? nativeCredentialSource()
  const endpointSource = dependencies.endpointSource ?? nativeGatewayEndpointSource()
  return () =>
    connectDevSession({
      connect: dependencies.connect,
      stage: environment.stage,
      gatewayBaseUrl: environment.gatewayBaseUrlOverride,
      surfaceKind: "desktop",
      credentialSource,
      endpointSource,
    }).then((session) => session.client)
}

export function hostAppGateway(
  environment: Pick<Environment, "stage" | "gatewayBaseUrlOverride">,
  dependencies: {
    readonly connect?: typeof connectWindow
    readonly endpointSource?: GatewayEndpointSource
  } = {},
): (credential: string) => Promise<WindowClient> {
  const endpointSource = dependencies.endpointSource ?? nativeGatewayEndpointSource()
  return (credential) =>
    connectAppSession(credential, {
      connect: dependencies.connect,
      stage: environment.stage,
      gatewayBaseUrl: environment.gatewayBaseUrlOverride,
      endpointSource,
    })
}
