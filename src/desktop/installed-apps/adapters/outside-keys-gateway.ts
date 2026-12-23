import { credentialBounds, type ClientGroups } from "@nessa/client/internal"
import { everyCredential } from "../../adapters/linked-device"
import {
  grantsFor,
  outsideKeysOf,
  outsidePrincipal,
  type OutsideKey,
  type OutsideScope,
} from "../model/outside-keys"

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

export function outsideKeysGateway(
  connected: () => Promise<OutsideKeysCalls>,
): OutsideKeysGateway {
  return {
    async list() {
      return outsideKeysOf(await everyCredential(await connected()))
    },
    async make(name, scope, requestId) {
      const { connection, organization } = await connected()
      const session = await connection.get()
      const principalId = outsidePrincipal(
        requestId,
        name,
        credentialBounds.principalIdBytes,
      )
      const result = await organization.issueCredential(
        {
          principal: { id: principalId, kind: "integration" },
          membership: {
            id: principalId,
            principalId,
            organizationId: session.organizationId,
            role: "member",
            state: "active",
          },
          expiresAt: null,
          grants: grantsFor(scope, session.organizationId, session.gatewayId),
        },
        { requestId },
      )
      return {
        credentialId: result.credential.id,
        ...("secret" in result ? { secret: result.secret } : {}),
      }
    },
    async revoke(credentialId, requestId) {
      const { organization } = await connected()
      await organization.revokeCredential({ credentialId }, { requestId })
    },
  }
}
