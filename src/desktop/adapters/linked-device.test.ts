import { ownerPhonePermissions } from "@nessa/client"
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

it("[AUTHZ-009|test|made-again-is-listed] lists a credential that allows nothing any more, so it can be removed", () => {
  expect(linkedDeviceOf(credential("person", ["nobody.used"]), "mine")).toMatchObject({
    access: "outdated",
  })
  for (const known of ["app.identity", "environment.serve", "credential.manage"])
    expect(
      linkedDeviceOf(credential("person", ["nobody.used", known]), "mine"),
    ).toBeUndefined()
})
