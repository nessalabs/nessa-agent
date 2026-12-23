import {
  knownPermissions,
  ownerPhonePermissions,
  pairedReaderPermissions,
  type CredentialMetadata,
} from "@nessa/client"
import { isOutsidePrincipal } from "../installed-apps/model/outside-keys"
import type { LinkedDevice } from "../model/linked-device"

/** `credential` as a linked device, or nothing. The session's own is never one. */
export function linkedDeviceOf(
  credential: CredentialMetadata,
  sessionId: string,
): LinkedDevice | undefined {
  if (
    credential.revokedAt !== null ||
    credential.id === sessionId ||
    isOutsidePrincipal(credential.principalId)
  )
    return undefined
  const access = accessOf(credential.grants.map((grant) => grant.action))
  return access && { credentialId: credential.id, issuedAt: credential.issuedAt, access }
}

function accessOf(actions: readonly string[]): LinkedDevice["access"] | undefined {
  const words = actions.join(" ")
  if (words === ownerPhonePermissions.join(" ")) return "full"
  if (words === pairedReaderPermissions.join(" ")) return "shared"
  return actions.some((action) => knownPermissions.has(action)) ? undefined : "outdated"
}
