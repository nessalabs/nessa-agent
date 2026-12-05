import { describe, expect, it } from "vitest"
import { fingerprint, macLinkView, type OrganizationFacts } from "./mac-link"

const acme: OrganizationFacts = {
  gatewayId: "gw-acme",
  organizationId: "acme",
  name: "Acme",
  keys: ["7f3a91c20b5ed4a8".padEnd(64, "0")],
  relay: "relay.acme.test:7443",
}

describe("macLinkView", () => {
  it("reads until the Mac answers", () => {
    expect(macLinkView(undefined, [acme])).toEqual({ kind: "reading" })
  })

  it("names the organization the Mac says it is linked to, signed in or not", () => {
    const link = {
      organizationId: "acme",
      organizationName: "Acme",
      registeredUntilMs: 1,
    }
    expect(macLinkView({ link }, [acme])).toEqual({
      kind: "linked",
      name: "Acme",
      organization: acme,
    })
    expect(macLinkView({ link: { ...link, organizationId: "other" } }, [acme])).toEqual({
      kind: "linked",
      name: "Acme",
      organization: undefined,
    })
  })

  it("offers each signed-in organization to link to while the Mac has no link", () => {
    expect(macLinkView({ gatewayKey: "ab".repeat(32) }, [acme])).toEqual({
      kind: "unlinked",
      organizations: [acme],
    })
  })

  it("says linking is off while the Mac has no key to link with", () => {
    expect(macLinkView({}, [acme])).toEqual({ kind: "off", organizations: [acme] })
  })
})

describe("fingerprint", () => {
  it("shows the key's first 16 hex digits in fours", () => {
    expect(fingerprint(acme.keys[0])).toBe("7f3a 91c2 0b5e d4a8")
  })
})
