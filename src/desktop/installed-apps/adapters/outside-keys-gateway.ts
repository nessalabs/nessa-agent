import {
  credentialBounds,
  gatewayReaderPermissions,
  readPermissions,
  refusalCode,
  workPermissions,
  type ClientGroups,
} from "@nessa/client/internal"
import { everyCredential } from "../../adapters/linked-device"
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

export type OutsideKeysCalls = Pick<ClientGroups, "connection" | "organization">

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

async function inWords<Answer>(change: Promise<Answer>): Promise<Answer> {
  try {
    return await change
  } catch (cause) {
    const words =
      refusalCode(cause) !== undefined
        ? "the gateway refused it"
        : "the gateway did not answer"
    throw new Error(words, { cause })
  }
}

export function outsideKeysGateway(
  connected: () => Promise<OutsideKeysCalls>,
): OutsideKeysGateway {
  return {
    async list() {
      const { credentials, outdated } = await everyCredential(await connected())
      return outsideKeysOf(credentials, outdated, scopeActions)
    },
    async make(name, scope, requestId) {
      const { connection, organization } = await connected()
      const session = await inWords(connection.get())
      const principalId = outsidePrincipal(
        requestId,
        name,
        credentialBounds.principalIdBytes,
      )
      const result = await inWords(
        organization.issueCredential(
          {
            principal: { id: principalId, kind: "integration" },
            membership: {
              id: principalId,
              principalId,
              organizationId: session.organizationId,
              role: "member",
              state: "active",
            },
            expiresAtSeconds: null,
            grants: grantsFor(
              scopeActions[scope],
              session.organizationId,
              session.gatewayId,
            ),
          },
          { requestId },
        ),
      )
      return {
        credentialId: result.credential.id,
        ...("secret" in result ? { secret: result.secret } : {}),
      }
    },
    async revoke(credentialId, requestId) {
      const { organization } = await connected()
      await inWords(organization.revokeCredential({ credentialId }, { requestId }))
    },
  }
}
