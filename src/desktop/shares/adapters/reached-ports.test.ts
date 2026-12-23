import { ProductMethod, type NessaClient } from "@nessa/client/internal"
import { answeringClient } from "@nessa/client/testing"
import { describe, expect, it } from "vitest"
import { reachedPorts } from "./reached-ports"

const mine = "a".repeat(64)
const kais = "b".repeat(64)

function clients(
  methods: readonly string[] = [
    ProductMethod.OrgKeys,
    ProductMethod.OrgAttestGateway,
    ProductMethod.OrgAttestSession,
    ProductMethod.ShareOffers,
  ],
) {
  let notify = () => {}
  const world = { organizations: ["acme-gw"] as string[] }
  const { calls: organization, asked } = answeringClient({
    "share.offers": () => ({
      offers: [
        {
          offerId: "o1",
          gatewayKey: mine,
          from: "saurav",
          subject: { kind: "person", id: "saurav" },
          offeredAtMs: 1,
        },
        {
          offerId: "o2",
          gatewayKey: kais,
          from: "kai",
          subject: { kind: "person", id: "saurav" },
          offeredAtMs: 1,
        },
      ],
    }),
  })
  const org = {
    productSession: { methods },
    calls: organization,
  } as unknown as NessaClient
  const laptop = {
    sessionUrl: "ws://127.0.0.1:1/session",
    calls: answeringClient({ "org.linkStatus": () => ({ gatewayKey: mine }) }).calls,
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
  return { ports, world, notify: () => notify(), asked }
}

describe("the reaches over the window's clients", () => {
  it("never reaches the Mac's own gateway", async () => {
    const { ports } = clients()
    const organization = await ports.organization()
    if (typeof organization === "string") throw new Error(organization)
    const { offers } = await organization.offers()
    expect(organization.organizationId).toBe("acme")
    expect(offers).toMatchObject([{ gatewayKey: kais, from: "kai" }])
  })

  it("returns unlinked without calling share.offers when share.offers or org.attestSession is unadvertised", async () => {
    for (const methods of [
      [ProductMethod.OrgKeys, ProductMethod.OrgAttestGateway],
      [ProductMethod.OrgKeys, ProductMethod.OrgAttestGateway, ProductMethod.ShareOffers],
      [
        ProductMethod.OrgKeys,
        ProductMethod.OrgAttestGateway,
        ProductMethod.OrgAttestSession,
      ],
    ]) {
      const { ports, asked } = clients(methods)
      expect(await ports.organization()).toBe("unlinked")
      expect(asked).toEqual([])
    }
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

  it("reads what a reached gateway shares over a session the reach alone can end", async () => {
    const { ports } = clients()
    const { calls, asked } = answeringClient({
      "share.received": () => ({ shares: [], serverNowMs: 3 }),
      "share.chats": () => ({ chats: [], complete: true }),
    })
    let closed = 0
    const session = { calls, close: () => (closed += 1) } as unknown as NessaClient
    const lent = ports.lend(session)
    lent.close()
    expect(closed).toBe(0)
    expect(await ports.received(lent, 1)).toEqual({ shares: [], nowMs: 3 })
    expect(await ports.chats(lent, "p")).toEqual({ rows: [], complete: true })
    expect(asked).toEqual([
      { method: "share.received", params: {} },
      { method: "share.chats", params: { channelId: "p" } },
    ])
  })
})
