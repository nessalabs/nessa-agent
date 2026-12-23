/**
 * Which of the gateway's credentials is a linked device: the one rule, read
 * by Settings › Linked devices (to list and revoke them) and by the share
 * dialog (to offer them as share targets). A linked device is a non-revoked
 * credential that is not this session's and whose grants are exactly a paired
 * device's: `conversation.read` alone, or exactly what the owner's phone
 * holds, in the order the gateway issues it. The wire's credential list has no device marker,
 * so a credential issued by hand with the same grants looks the same. Whether a
 * share to it is admitted stays the gateway's to say
 * (`share_target_not_paired`); this only decides what is offered.
 */
import { ownerPhonePermissions, type CredentialMetadata } from "@nessa/client"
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
  const actions = credential.grants.map((grant) => grant.action).join(" ")
  const fullAccess = actions === OWNER_PHONE_ACTIONS
  if (!fullAccess && actions !== "conversation.read" && actions !== RETIRED_PHONE_ACTIONS)
    return undefined
  return { credentialId: credential.id, issuedAt: credential.issuedAt, fullAccess }
}

const OWNER_PHONE_ACTIONS = ownerPhonePermissions.join(" ")

/**
 * What a phone held before each kind of work had its own permission. It can do
 * none of that work now, and stays listed so that it can be removed.
 */
const RETIRED_PHONE_ACTIONS = "conversation.read conversation.write server.read"
