import { describe, expect, it, vi } from "vitest"
import {
  NessaRpcError,
  ProductMethod,
  type OrganizationLinkStatusResult,
  type ShareOffersListResult,
} from "@nessa/client/internal"
import type { OrgLinkPorts } from "./link-mac"
import { offerKeeper, offerTitle } from "./offer-keeper"

type ShareOfferView = ShareOffersListResult["items"][number]

const MAC_KEY = "a".repeat(64)
const DAY = 24 * 60 * 60 * 1000
const LIFE = 30 * DAY

function world() {
  const mac = {
    linked: true as boolean,
    until: 20 * DAY,
    attest: async () => ({ statement: "sealed", untilMs: 1, serverNowMs: 0 }),
    sharedWith: [] as { kind: "person" | "group"; id: string }[],
    complete: true,
    links: 0,
    beforeLink: async () => {},
  }
  const org = {
    methods: [
      ProductMethod.OrganizationListKeys,
      ProductMethod.OrganizationAttestGateway,
      ProductMethod.ShareOffersList,
      ProductMethod.ShareOffersCreate,
      ProductMethod.ShareOffersRevoke,
    ] as string[],
    keysCalls: 0,
    sentOffersCalls: 0,
    offers: [] as ShareOfferView[],
    next: 1,
    withdrawn: 0,
    gone: new Set<string>(),
    posted: [] as { relay?: string; title?: string }[],
  }
  let now = 0
  const status = (): OrganizationLinkStatusResult => ({
    gatewayKey: MAC_KEY,
    ...(mac.linked
      ? {
          link: {
            organizationId: "acme",
            organizationName: "Acme",
            keys: ["c".repeat(64)],
            registeredUntilMs: mac.until,
            renewFromMs: mac.until - LIFE / 2,
            relay: "relay.acme.test:7443",
          },
          sharedWith: mac.sharedWith,
          sharedWithComplete: mac.complete,
        }
      : {}),
  })
  const ports = (name = "w"): OrgLinkPorts => ({
    mac: async () => ({
      org: {
        linkStatus: async () => status(),
        gatewayProof: async () => ({
          gatewayKey: MAC_KEY,
          proof: "d".repeat(128),
          provedAtMs: now,
        }),
        link: async (params) => {
          await mac.beforeLink()
          if (params.renews !== undefined && (!mac.linked || params.renews !== mac.until))
            throw new NessaRpcError("revision_moved", "changed")
          mac.links += 1
          mac.until = now + LIFE
          return status()
        },
        unlink: async () => ({ removedShares: 0 }),
      },
    }),
    organizations: () => [{ gatewayId: "org-gw", label: "acme.example" }],
    organizationWaiting: () => false,
    organization: async () => ({
      productSession: { principalId: "owner", methods: [...org.methods] },
      org: {
        keys: async () => {
          org.keysCalls += 1
          return {
            organizationId: "acme",
            organizationName: "Acme",
            items: ["c".repeat(64)],
            relay: "relay.acme.test:7443",
          }
        },
        attestGateway: () => mac.attest(),
      },
      shares: {
        sentOffers: async () => {
          org.sentOffersCalls += 1
          return { items: [...org.offers] }
        },
        offer: async (params) => {
          const offerId = `offer-${org.next++}`
          org.posted.push({ relay: params.relay, title: params.title })
          org.offers.push({
            offerId,
            gatewayKey: params.gatewayKey,
            from: "owner",
            subject: params.subject,
            offeredAtMs: now,
          })
          return { offerId }
        },
        offerRevoke: async (offerId) => {
          if (org.gone.has(offerId)) throw new NessaRpcError("offer_not_found", "gone")
          org.offers = org.offers.filter((offer) => offer.offerId !== offerId)
          org.withdrawn += 1
        },
        candidates: async () => ({ people: [], teams: [], complete: true }),
      },
    }),
    onOrganizations: () => () => {},
    macName: async () => `Mac of ${name}`,
    now: () => now,
    newId: () => crypto.randomUUID(),
  })
  return { mac, org, ports, tick: (ms: number) => (now += ms) }
}

const subjectsOf = (offers: readonly ShareOfferView[]) =>
  offers.map((offer) => `${offer.subject.kind}:${offer.subject.id}`).sort()

describe("offerKeeper", () => {
  it("offers each person and team the Mac shares with once, through the link's relay", async () => {
    const { mac, org, ports } = world()
    mac.sharedWith = [
      { kind: "person", id: "kai" },
      { kind: "group", id: "design" },
    ]
    const keeper = offerKeeper(ports())
    keeper.ask()
    await keeper.settled()
    expect(subjectsOf(org.offers)).toEqual(["group:design", "person:kai"])
    expect(org.posted).toEqual([
      { relay: "relay.acme.test:7443", title: "Mac of w" },
      { relay: "relay.acme.test:7443", title: "Mac of w" },
    ])
  })

  it("two windows that both post leave one offer per subject once either runs again", async () => {
    const { mac, org, ports } = world()
    mac.sharedWith = [{ kind: "person", id: "kai" }]
    const one = offerKeeper(ports("one"))
    const two = offerKeeper(ports("two"))
    one.ask()
    two.ask()
    await Promise.all([one.settled(), two.settled()])
    expect(subjectsOf(org.offers)).toEqual(["person:kai"])
  })

  it("withdraws an offer once its share ends, and everything once the Mac is unlinked", async () => {
    const { mac, org, ports } = world()
    mac.sharedWith = [
      { kind: "person", id: "kai" },
      { kind: "person", id: "mo" },
    ]
    const keeper = offerKeeper(ports())
    keeper.ask()
    await keeper.settled()
    mac.sharedWith = [{ kind: "person", id: "kai" }]
    keeper.ask()
    await keeper.settled()
    expect(subjectsOf(org.offers)).toEqual(["person:kai"])
    mac.linked = false
    keeper.ask()
    await keeper.settled()
    expect(org.offers).toEqual([])
  })

  it("an offer another window withdrew first is not a failure", async () => {
    const { mac, org, ports } = world()
    mac.sharedWith = [{ kind: "person", id: "kai" }]
    const keeper = offerKeeper(ports())
    keeper.ask()
    await keeper.settled()
    org.gone.add(org.offers[0].offerId)
    mac.sharedWith = []
    keeper.ask()
    await keeper.settled()
    expect(org.withdrawn).toBe(0)
  })

  it("renews a link with less than half its registration left, with a fresh proof", async () => {
    const { mac, ports, tick } = world()
    mac.until = 10 * DAY
    const keeper = offerKeeper(ports())
    keeper.ask()
    await keeper.settled()
    expect(mac.links).toBe(1)
    tick(DAY)
    keeper.ask()
    await keeper.settled()
    expect(mac.links).toBe(1)
    tick(LIFE / 2 + DAY)
    keeper.ask()
    await keeper.settled()
    expect(mac.links).toBe(2)
  })

  it("a renewal still on its way when the Mac is unlinked does not link it again", async () => {
    const { mac, org, ports } = world()
    mac.until = 10 * DAY
    mac.sharedWith = [{ kind: "person", id: "kai" }]
    org.offers.push({
      offerId: "offer-0",
      gatewayKey: MAC_KEY,
      from: "owner",
      subject: { kind: "person", id: "kai" },
      offeredAtMs: 0,
    })
    mac.beforeLink = async () => {
      mac.linked = false
    }
    const keeper = offerKeeper(ports())
    keeper.ask()
    await keeper.settled()
    expect(mac.linked).toBe(false)
    expect(mac.links).toBe(0)
    expect(org.offers).toEqual([])
  })

  it("a renewal the organization refuses still leaves the offers kept in step", async () => {
    const { mac, org, ports } = world()
    mac.until = 10 * DAY
    mac.attest = async () => {
      throw new NessaRpcError("gateway_proof_invalid", "skew")
    }
    org.offers.push({
      offerId: "offer-0",
      gatewayKey: MAC_KEY,
      from: "owner",
      subject: { kind: "person", id: "kai" },
      offeredAtMs: 0,
    })
    const keeper = offerKeeper(ports())
    keeper.ask()
    await keeper.settled()
    expect(mac.links).toBe(0)
    expect(org.offers).toEqual([])
  })

  it("keeps offers it cannot tell are unwanted when the Mac's list is cut short", async () => {
    const { mac, org, ports } = world()
    mac.sharedWith = [
      { kind: "person", id: "kai" },
      { kind: "person", id: "mo" },
    ]
    const keeper = offerKeeper(ports())
    keeper.ask()
    await keeper.settled()
    mac.sharedWith = [{ kind: "person", id: "kai" }]
    mac.complete = false
    keeper.ask()
    await keeper.settled()
    expect(subjectsOf(org.offers)).toEqual(["person:kai", "person:mo"])
  })

  it("an ask while a run goes runs once more after it", async () => {
    const { mac, org, ports } = world()
    const keeper = offerKeeper(ports())
    keeper.ask()
    mac.sharedWith = [{ kind: "person", id: "kai" }]
    keeper.ask()
    await keeper.settled()
    expect(subjectsOf(org.offers)).toEqual(["person:kai"])
  })

  it("makes no organization.listKeys calls and logs no warnings for a gateway that does not advertise org attestation", async () => {
    const warn = vi.spyOn(console, "warn").mockImplementation(() => {})
    const { mac, org, ports } = world()
    org.methods = ["sessions.list"]
    mac.sharedWith = [{ kind: "person", id: "kai" }]
    const keeper = offerKeeper(ports())
    keeper.ask()
    await keeper.settled()
    expect(org.keysCalls).toBe(0)
    expect(org.sentOffersCalls).toBe(0)
    expect(org.offers).toEqual([])
    expect(warn).not.toHaveBeenCalled()
    warn.mockRestore()
  })

  it("skips shareOffers.list sync without warnings when any share offer method is unadvertised", async () => {
    const shareMethods = [
      ProductMethod.ShareOffersList,
      ProductMethod.ShareOffersCreate,
      ProductMethod.ShareOffersRevoke,
    ]
    for (const missing of shareMethods) {
      const warn = vi.spyOn(console, "warn").mockImplementation(() => {})
      const { mac, org, ports } = world()
      org.methods = [
        ProductMethod.OrganizationListKeys,
        ProductMethod.OrganizationAttestGateway,
        ...shareMethods.filter((method) => method !== missing),
      ]
      mac.sharedWith = [{ kind: "person", id: "kai" }]
      const keeper = offerKeeper(ports())
      keeper.ask()
      await keeper.settled()
      expect(org.keysCalls).toBe(1)
      expect(org.sentOffersCalls).toBe(0)
      expect(org.offers).toEqual([])
      expect(warn).not.toHaveBeenCalled()
      warn.mockRestore()
    }
  })
})

describe("offerTitle", () => {
  it("keeps whole characters up to 200 bytes", () => {
    expect(offerTitle("  Saurav's Mac ")).toBe("Saurav's Mac")
    const long = offerTitle("é".repeat(150))
    expect(new TextEncoder().encode(long).length).toBe(200)
    expect(long).toBe("é".repeat(100))
  })
})
