import {
  ownerPhonePermissions,
  pairedReaderPermissions,
  type ClientGroups,
  type CredentialMetadata,
} from "@nessa/client/internal"
import { isOutsidePrincipal } from "../installed-apps/model/outside-keys"
import type { LinkedDevice } from "../model/linked-device"

/** `credential` as a linked device, or nothing. The session's own is never one. */
export function linkedDeviceOf(
  credential: CredentialMetadata,
  sessionId: string,
  outdated: ReadonlySet<string>,
): LinkedDevice | undefined {
  if (
    credential.revokedAt !== null ||
    credential.id === sessionId ||
    isOutsidePrincipal(credential.principalId)
  )
    return undefined
  const access = outdated.has(credential.id)
    ? "outdated"
    : accessOf(credential.grants.map((grant) => grant.action))
  return access && { credentialId: credential.id, issuedAt: credential.issuedAt, access }
}

function accessOf(actions: readonly string[]): LinkedDevice["access"] | undefined {
  const words = actions.join(" ")
  if (words === ownerPhonePermissions.join(" ")) return "full"
  if (words === pairedReaderPermissions.join(" ")) return "shared"
  return undefined
}

export async function linkedDevicesOf({
  connection,
  organization,
}: Pick<ClientGroups, "connection" | "organization">): Promise<readonly LinkedDevice[]> {
  const session = connection.get()
  const devices: LinkedDevice[] = []
  let after: string | undefined
  do {
    const [{ credentialId }, page] = await Promise.all([
      session,
      organization.listCredentials(after === undefined ? {} : { after }),
    ])
    const outdated = new Set(page.outdated)
    for (const credential of page.credentials) {
      const device = linkedDeviceOf(credential, credentialId, outdated)
      if (device) devices.push(device)
    }
    after = page.next
  } while (after !== undefined)
  return devices
}
