import { ProductMethod, type WindowClient } from "@nessa/client/internal"
import { answeringClient } from "@nessa/client/testing"
import { describe, expect, it } from "vitest"
import { reachedPorts } from "./reached-ports"

const mine = "a".repeat(64)
const kais = "b".repeat(64)

function clients(
  methods: readonly string[] = [
    ProductMethod.OrganizationListKeys,
    ProductMethod.OrganizationAttestGateway,
    ProductMethod.OrganizationAttestGuest,
    ProductMethod.ShareOffersList,
  ],
) {
  let notify = () => {}
  const world = { organizations: ["acme-gw"] as string[] }
  const { calls: organization, asked } = answeringClient({
    "shareOffers.list": () => ({
      items: [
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
    ...organization,
  } as unknown as WindowClient
  const laptop = {
    sessionUrl: "ws://127.0.0.1:1/session",
    ...answeringClient({ "organization.getLink": () => ({ gatewayKey: mine }) }).calls,
  } as unknown as WindowClient
  let connected: (client: object) => void = () => {}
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
    onClient: (listener) => {
      connected = listener
      listener(laptop)
      return () => {}
    },
    source: () => ({ guests() {}, onGuestRefused: () => () => {}, dispose() {} }),
    newId: () => "id",
  })
  return { ports, world, notify: () => notify(), connected: () => connected({}), asked }
}

describe("the reaches over the window's clients", () => {
  it("never reaches the Mac's own gateway", async () => {
    const { ports } = clients()
    const organization = await ports.organization()
    if (typeof organization === "string") throw new Error(organization)
    expect(await organization.offers()).toMatchObject({
      unread: [],
      items: [
        { gatewayKey: kais, from: { kind: "person", id: "kai", organizationId: "acme" } },
      ],
    })
  })

  it("returns unlinked without calling shareOffers.list when shareOffers.list or organization.attestGuest is unadvertised", async () => {
    for (const methods of [
      [ProductMethod.OrganizationListKeys, ProductMethod.OrganizationAttestGateway],
      [
        ProductMethod.OrganizationListKeys,
        ProductMethod.OrganizationAttestGateway,
        ProductMethod.ShareOffersList,
      ],
      [
        ProductMethod.OrganizationListKeys,
        ProductMethod.OrganizationAttestGateway,
        ProductMethod.OrganizationAttestGuest,
      ],
    ]) {
      const { ports, asked } = clients(methods)
      expect(await ports.organization()).toBe("unlinked")
      expect(asked).toEqual([])
    }
  })

  it("asks for offers again only when a gateway the window is signed in to, or its own client, changes", () => {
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
    run.connected()
    run.notify()
    expect(heard).toBe(2)
  })

  it("reads what a reached gateway shares over a session the reach alone can end", async () => {
    const { ports } = clients()
    const { calls, asked } = answeringClient({
      "shares.listReceived": () => ({ items: [], serverNowMs: 3 }),
      "shares.listSessions": () => ({ items: [], complete: true }),
    })
    let closed = 0
    const session = { ...calls, close: () => (closed += 1) } as unknown as WindowClient
    const lent = ports.lend(session)
    lent.close()
    expect(closed).toBe(0)
    expect(await ports.received(lent, 1)).toEqual({ shares: [], nowMs: 3 })
    expect(await ports.chats(lent, "p")).toEqual({ rows: [], complete: true })
    expect(asked).toEqual([
      { method: "shares.listReceived", params: {} },
      { method: "shares.listSessions", params: { projectId: "p" } },
    ])
  })
})
