import {
  ownerPhonePermissions,
  type ClientGroups,
  type CredentialMetadata,
} from "@nessa/client/internal"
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
  const access = ACCESS.get(actions)
  return access && { credentialId: credential.id, issuedAt: credential.issuedAt, access }
}

const ACCESS = new Map<string, LinkedDevice["access"]>([
  [ownerPhonePermissions.join(" "), "full"],
  ["conversation.read", "shared"],
  ["conversation.read conversation.write server.read", "outdated"],
])

export async function everyCredential({
  organization,
}: Pick<ClientGroups, "organization">): Promise<readonly CredentialMetadata[]> {
  const all: CredentialMetadata[] = []
  let after: string | undefined
  do {
    const page = await organization.listCredentials(after === undefined ? {} : { after })
    all.push(...page.credentials)
    after = page.next
  } while (after !== undefined)
  return all
}

export async function linkedDevicesOf(
  calls: Pick<ClientGroups, "connection" | "organization">,
): Promise<readonly LinkedDevice[]> {
  const [session, credentials] = await Promise.all([
    calls.connection.get(),
    everyCredential(calls),
  ])
  return credentials.flatMap(
    (credential) => linkedDeviceOf(credential, session.credentialId) ?? [],
  )
}
