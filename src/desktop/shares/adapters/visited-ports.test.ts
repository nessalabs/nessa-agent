import { ProductMethod, type WindowClient } from "@nessa/client/internal"
import { answeringClient } from "@nessa/client/testing"
import { describe, expect, it } from "vitest"
import { visitedPorts, type VisitingHome } from "./visited-ports"

const visiting = [ProductMethod.VisitorsListOffers, ProductMethod.VisitorsAttest]

function home(
  gatewayId: string,
  shares: readonly string[],
  methods: readonly string[] = visiting,
): VisitingHome {
  const { calls } = answeringClient({
    "visitors.listOffers": () => ({
      items: shares.map((organization) => ({
        organization: { organization, name: organization.toUpperCase() },
        subject: { kind: "person", id: "ada", organizationId: gatewayId },
        offerRevision: 1,
      })),
      serverNowMs: 1,
      complete: true,
    }),
  })
  return {
    gatewayId,
    client: { productSession: { methods }, ...calls } as unknown as WindowClient,
  }
}

function visited(
  homes: () => readonly VisitingHome[],
  away: () => readonly string[] = () => [],
) {
  const asked: (readonly string[])[] = []
  const ports = visitedPorts({
    homes: async (last) => {
      asked.push(last)
      return { homes: homes(), away: away() }
    },
    onGateways: () => () => {},
    organizationIds: () => [],
    onClient: () => () => {},
    source: () => ({ guests() {}, onGuestRefused: () => () => {}, dispose() {} }),
    newId: () => "id",
  })
  return { ports, asked }
}

describe("the organizations the window visits", () => {
  it("[VISIT-017|test|every-home-is-asked] are what every gateway it is signed in to offers, each by name and who named it", async () => {
    const homes = [
      home("mac", []),
      home("acme", ["globex", "initech"]),
      home("b", ["globex"]),
    ]
    const { ports } = visited(() => homes)
    const organization = await ports.organization()
    if (typeof organization === "string") throw new Error(organization)
    expect(await organization.offers()).toEqual({
      items: [
        {
          gatewayKey: "globex",
          title: "GLOBEX",
          through: expect.stringMatching(/^acme#/),
        },
        {
          gatewayKey: "initech",
          title: "INITECH",
          through: expect.stringMatching(/^acme#/),
        },
        {
          gatewayKey: "globex",
          title: "GLOBEX",
          through: expect.stringMatching(/^b#/),
        },
      ],
      unread: [],
    })
  })

  it("[VISIT-017|test|unread-home-ends-nothing] keep going through the homes that answer while another is away", async () => {
    let homes = [home("acme", ["globex"]), home("b", ["initech"])]
    let away: string[] = []
    const { ports } = visited(
      () => homes,
      () => away,
    )
    const read = async () => {
      const organization = await ports.organization()
      if (typeof organization === "string") throw new Error(organization)
      return organization.offers()
    }
    const [globex, initech] = (await read()).items
    homes = homes.slice(0, 1)
    away = ["b"]
    expect(await read()).toEqual({ items: [globex], unread: [initech?.through] })
    away = []
    expect(await read()).toEqual({ items: [globex], unread: [] })
    homes = [home("acme", ["globex"])]
    expect((await read()).items[0]?.through).not.toBe(globex?.through)
  })

  it("are none where no home sends visitors, and stay while a home is away", async () => {
    let homes: readonly VisitingHome[] = [home("mac", []), home("old", [], [])]
    let away: string[] = []
    const { ports, asked } = visited(
      () => homes,
      () => away,
    )
    await ports.organization()
    homes = []
    away = ["mac"]
    expect(await ports.organization()).toBe("unreachable")
    homes = [home("old", [], [])]
    away = []
    expect(await ports.organization()).toBe("unlinked")
    expect(asked).toEqual([[], ["mac"], ["mac"]])
  })
})
