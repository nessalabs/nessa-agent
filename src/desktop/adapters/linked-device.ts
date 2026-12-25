import {
  ownerPhonePermissions,
  pairedReaderPermissions,
  type ClientGroups,
  type ProductCredentialMetadata,
} from "@nessa/client/internal"
import { isOutsidePrincipal } from "../installed-apps/model/outside-keys"
import type { LinkedDevice } from "../model/linked-device"

/** `credential` as a linked device, or nothing. The session's own is never one. */
export function linkedDeviceOf(
  credential: ProductCredentialMetadata,
  sessionId: string,
  outdated: ReadonlySet<string>,
): LinkedDevice | undefined {
  if (
    credential.revokedAtSeconds !== null ||
    credential.id === sessionId ||
    isOutsidePrincipal(credential.principalId)
  )
    return undefined
  const access = outdated.has(credential.id)
    ? "outdated"
    : accessOf(credential.grants.map((grant) => grant.action))
  return (
    access && {
      credentialId: credential.id,
      issuedAt: credential.issuedAtSeconds,
      access,
    }
  )
}

function accessOf(actions: readonly string[]): LinkedDevice["access"] | undefined {
  const words = actions.join(" ")
  if (words === ownerPhonePermissions.join(" ")) return "full"
  if (words === pairedReaderPermissions.join(" ")) return "shared"
  return undefined
}

export async function everyCredential({
  organization,
}: Pick<ClientGroups, "organization">): Promise<{
  readonly credentials: readonly ProductCredentialMetadata[]
  readonly outdated: ReadonlySet<string>
}> {
  const credentials: ProductCredentialMetadata[] = []
  const outdated = new Set<string>()
  let after: string | undefined
  do {
    const page = await organization.listCredentials(after === undefined ? {} : { after })
    credentials.push(...page.items)
    for (const id of page.outdated ?? []) outdated.add(id)
    after = page.next
  } while (after !== undefined)
  return { credentials, outdated }
}

export async function linkedDevicesOf(
  calls: Pick<ClientGroups, "connection" | "organization">,
): Promise<readonly LinkedDevice[]> {
  const [session, { credentials, outdated }] = await Promise.all([
    calls.connection.get(),
    everyCredential(calls),
  ])
  return credentials.flatMap(
    (credential) => linkedDeviceOf(credential, session.credentialId, outdated) ?? [],
  )
}
