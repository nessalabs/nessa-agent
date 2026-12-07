import { describe, expect, it } from "vitest"
import type { NessaClient } from "@nessa/client"
import { reachedPorts } from "./reached-ports"

function clients() {
  let notify = () => {}
  const world = { organizations: ["acme-gw"] as string[] }
  const org = {
    shares: {
      offers: async () => ({
        offers: [
          {
            offerId: "o1",
            gatewayKey: "mine",
            from: "saurav",
            subject: {},
            offeredAtMs: 1,
          },
          { offerId: "o2", gatewayKey: "kais", from: "kai", subject: {}, offeredAtMs: 1 },
        ],
      }),
    },
  } as unknown as NessaClient
  const laptop = {
    sessionUrl: "ws://127.0.0.1:1/session",
    org: { linkStatus: async () => ({ gatewayKey: "mine" }) },
  } as unknown as NessaClient
  const ports = reachedPorts({
    organization: async () => ({
      gatewayId: "acme-gw",
      organizationId: "acme",
      client: org,
    }),
    mac: async () => laptop,
    bridged: {
      credentialSource: (() => {}) as never,
      stage: "test" as never,
    },
    onGateways: (listener) => {
      notify = listener
      return () => {}
    },
    organizationIds: () => world.organizations,
    source: () => ({ guests() {}, onGuestRefused: () => () => {}, dispose() {} }),
    newId: () => "id",
  })
  return { ports, world, notify: () => notify() }
}

describe("the reaches over the window's clients", () => {
  it("never reaches the Mac's own gateway", async () => {
    const { ports } = clients()
    const organization = await ports.organization()
    if (typeof organization === "string") throw new Error(organization)
    const { offers } = await organization.offers()
    expect(organization.organizationId).toBe("acme")
    expect(offers).toMatchObject([{ gatewayKey: "kais", from: "kai" }])
  })

  it("asks for offers again only when the organizations the window is connected to change", () => {
    const run = clients()
    let heard = 0
    run.ports.onOrganizations(() => {
      heard += 1
    })
    run.notify()
    expect(heard).toBe(0)
    run.world.organizations = ["acme-gw", "globex-gw"]
    run.notify()
    run.notify()
    expect(heard).toBe(1)
  })
})
