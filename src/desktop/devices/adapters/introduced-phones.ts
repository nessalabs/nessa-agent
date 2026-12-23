import type { PairingIntroduction, PairingOwnerStatus } from "@nessa/client/internal"
import {
  bytesToHex,
  deviceKeyFingerprint,
  shortFingerprint,
} from "../../settings/model/device-key"
import type { IntroducedPhone } from "../model/introduced-phones"

const platformNames: Record<PairingIntroduction["platform"], string> = {
  ios: "iPhone",
}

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

export async function introducedPhones(
  statuses: readonly PairingOwnerStatus[],
): Promise<readonly IntroducedPhone[]> {
  const phones = await Promise.all(statuses.map(introducedPhone))
  return phones.filter((phone): phone is IntroducedPhone => phone !== undefined)
}
