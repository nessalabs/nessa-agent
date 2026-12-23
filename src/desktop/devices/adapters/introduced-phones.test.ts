import type { PairingOwnerStatus } from "@nessa/client/internal"
import { expect, it } from "vitest"
import { introducedPhones } from "./introduced-phones"

const claimed: PairingOwnerStatus = {
  invitationId: Array.from({ length: 16 }, () => 1),
  consentId: Array.from({ length: 16 }, () => 2),
  generation: 1,
  class: "gateway-conversation-read",
  grant: { action: "conversation.read", resource: { organizationId: "o", id: "g" } },
  createdAtMs: 10,
  expiresAtMs: 1_000,
  phase: "claimed",
  claimedDeviceKey: Array.from({ length: 32 }, () => 4),
  cleanupPending: false,
}

const introduction = {
  source: "nessaCloud" as const,
  deviceName: "Kitchen iPhone",
  platform: "ios" as const,
  phoneKey: Array.from({ length: 32 }, () => 5),
}

it("[NINTRO-001|test|non-introduced-pending-not-a-tile] a pending code pairing, an allowed introduction and an unclaimed one are not waiting phones", async () => {
  const phones = await introducedPhones([
    claimed,
    { ...claimed, introduction, phase: "approved" },
    { ...claimed, introduction, claimedDeviceKey: undefined },
    { ...claimed, introduction, invitationId: Array.from({ length: 16 }, () => 7) },
  ])
  expect(
    phones.map((each) => [each.invitationId, each.deviceName, each.platform]),
  ).toEqual([["07".repeat(16), "Kitchen iPhone", "iPhone"]])
})
