import {
  credentialBounds,
  gatewayReaderPermissions,
  readPermissions,
  workPermissions,
  type AuthApi,
  type CredentialApi,
} from "@nessa/client/internal"
import {
  grantsFor,
  outsideKeysOf,
  outsidePrincipal,
  type OutsideKey,
  type OutsideScope,
  type ScopeActions,
} from "../model/outside-keys"

export const scopeActions: ScopeActions = {
  health: gatewayReaderPermissions,
  chats: [...readPermissions, ...workPermissions],
}

export interface OutsideKeysClient {
  readonly auth: Pick<AuthApi, "session">
  readonly credentials: CredentialApi
}

/** A made key: the secret only when this was the request's first answer. */
export interface MadeKey {
  readonly credentialId: string
  readonly secret?: string
}

export interface OutsideKeysGateway {
  list(): Promise<OutsideKey[]>
  make(name: string, scope: OutsideScope, requestId: string): Promise<MadeKey>
  revoke(credentialId: string, requestId: string): Promise<void>
}

export function outsideKeysGateway(
  connected: () => Promise<OutsideKeysClient>,
): OutsideKeysGateway {
  return {
    async list() {
      const client = await connected()
      const listed = await client.credentials.list()
      return outsideKeysOf(listed.credentials, listed.outdated, scopeActions)
    },
    async make(name, scope, requestId) {
      const client = await connected()
      const session = await client.auth.session()
      const principalId = outsidePrincipal(
        requestId,
        name,
        credentialBounds.principalIdBytes,
      )
      const result = await client.credentials.issue({
        requestId,
        principal: { id: principalId, kind: "integration" },
        membership: {
          id: principalId,
          principalId,
          organizationId: session.organizationId,
          role: "member",
          state: "active",
        },
        expiresAt: null,
        grants: grantsFor(scopeActions[scope], session.organizationId, session.gatewayId),
      })
      return {
        credentialId: result.credential.id,
        ...("secret" in result ? { secret: result.secret } : {}),
      }
    },
    async revoke(credentialId, requestId) {
      await (await connected()).credentials.revoke(credentialId, requestId)
    },
  }
}
