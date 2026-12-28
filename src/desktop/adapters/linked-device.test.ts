import { ownerPhonePermissions } from "@nessa/client/internal"
import { expect, it } from "vitest"
import { outsidePrincipal } from "../installed-apps/model/outside-keys"
import { linkedDeviceOf } from "./linked-device"

const credential = (principalId: string, actions: string[]) => ({
  id: "c",
  principalId,
  organizationId: "org",
  audienceId: "gw",
  issuedAtSeconds: 1,
  expiresAtSeconds: null,
  revokedAtSeconds: null,
  grants: actions.map((action) => ({
    action,
    resource: { organizationId: "org", id: "gw" },
  })),
})

it("never takes an outside app's key for a linked device, whatever its grants", () => {
  const phone = [...ownerPhonePermissions]
  expect(linkedDeviceOf(credential("person", phone), "mine", new Set())).toMatchObject({
    access: "full",
  })
  expect(
    linkedDeviceOf(
      credential(outsidePrincipal("1", "Board", 256), phone),
      "mine",
      new Set(),
    ),
  ).toBeUndefined()
})

it("[AUTHZ-009|test|made-again-is-listed] lists what the gateway says to make again, whatever it holds", () => {
  for (const actions of [["nobody.used"], [...ownerPhonePermissions]]) {
    const device = credential("person", actions)
    expect(linkedDeviceOf(device, "mine", new Set([device.id]))).toMatchObject({
      access: "outdated",
    })
    expect(linkedDeviceOf(device, device.id, new Set([device.id]))).toBeUndefined()
  }
  expect(
    linkedDeviceOf(credential("person", ["nobody.used"]), "mine", new Set()),
  ).toBeUndefined()
})
