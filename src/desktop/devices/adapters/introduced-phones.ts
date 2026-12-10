/**
 * What `pairing.pending` and `pairing.waiting` say of an introduced
 * enrollment, read into the window's {@link IntroducedPhone}: total over the
 * owner status, so a record that is not a waiting introduction is none.
 */
import type { PairingIntroduction, PairingOwnerStatus } from "@nessa/client"
import {
  bytesToHex,
  deviceKeyFingerprint,
  shortFingerprint,
} from "../../settings/model/device-key"
import type { IntroducedPhone } from "../model/introduced-phones"

/** Each platform an introduction names, as people say it. */
const platformNames: Record<PairingIntroduction["platform"], string> = {
  ios: "iPhone",
}

/**
 * The phone an enrollment introduces, or `undefined` for one that is not an
 * introduction still waiting for the owner: a code pairing, one already
 * allowed or ended, or one whose claimed key is missing.
 */
export async function introducedPhone(
  status: PairingOwnerStatus,
): Promise<IntroducedPhone | undefined> {
  const introduction = status.introduction
  const claimed = status.claimedDeviceKey
  if (!introduction || !claimed || status.phase !== "claimed") return undefined
  const fingerprint = await deviceKeyFingerprint(Uint8Array.from(claimed)).catch(
    () => undefined,
  )
  if (fingerprint === undefined) return undefined
  return {
    invitationId: bytesToHex(status.invitationId),
    deviceKey: bytesToHex(claimed),
    deviceName: introduction.deviceName,
    platform: platformNames[introduction.platform],
    fingerprint,
    shortFingerprint: shortFingerprint(fingerprint),
    requestedAtMs: status.createdAtMs,
    expiresAtMs: status.expiresAtMs,
  }
}

/** Every waiting phone among `statuses`, in the order the gateway listed them. */
export async function introducedPhones(
  statuses: readonly PairingOwnerStatus[],
): Promise<readonly IntroducedPhone[]> {
  const phones = await Promise.all(statuses.map(introducedPhone))
  return phones.filter((phone): phone is IntroducedPhone => phone !== undefined)
}
