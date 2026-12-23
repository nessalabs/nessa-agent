import { ownerPhonePermissions } from "@nessa/client/internal"
import { expect, it } from "vitest"
import { outsidePrincipal } from "../installed-apps/model/outside-keys"
import { linkedDeviceOf } from "./linked-device"

const credential = (principalId: string, actions: string[]) => ({
  id: "c",
  principalId,
  organizationId: "org",
  audienceId: "gw",
  issuedAt: 1,
  expiresAt: null,
  revokedAt: null,
  grants: actions.map((action) => ({
    action,
    resource: { organizationId: "org", id: "gw" },
  })),
})

it("never takes an outside app's key for a linked device, whatever its grants", () => {
  const phone = [...ownerPhonePermissions]
  expect(linkedDeviceOf(credential("person", phone), "mine")).toMatchObject({
    access: "full",
  })
  expect(
    linkedDeviceOf(credential(outsidePrincipal("1", "Board", 256), phone), "mine"),
  ).toBeUndefined()
})

it("still lists a phone paired before the permissions were split, so it can be removed", () => {
  const before = ["conversation.read", "conversation.write", "server.read"]
  expect(linkedDeviceOf(credential("person", before), "mine")).toMatchObject({
    access: "outdated",
  })
})
