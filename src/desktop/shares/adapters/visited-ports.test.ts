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

function visited(homes: () => readonly VisitingHome[] | "unreachable") {
  const asked: (readonly string[])[] = []
  const ports = visitedPorts({
    homes: async (last) => {
      asked.push(last)
      return homes()
    },
    onGateways: () => () => {},
    organizationIds: () => [],
    source: () => ({ guests() {}, onGuestRefused: () => () => {}, dispose() {} }),
    newId: () => "id",
  })
  return { ports, asked }
}

describe("the organizations the window visits", () => {
  it("[VISIT-017|test|every-home-is-asked] are what every gateway it is signed in to offers, each once by name", async () => {
    const homes = [
      home("mac", []),
      home("acme", ["globex", "initech"]),
      home("b", ["globex"]),
    ]
    const { ports } = visited(() => homes)
    const organization = await ports.organization()
    if (typeof organization === "string") throw new Error(organization)
    expect(await organization.offers()).toEqual([
      { gatewayKey: "globex", title: "GLOBEX" },
      { gatewayKey: "initech", title: "INITECH" },
    ])
  })

  it("start again only when a home or its client is another one", async () => {
    let homes = [home("acme", [])]
    const { ports } = visited(() => homes)
    const id = async () => {
      const organization = await ports.organization()
      if (typeof organization === "string") throw new Error(organization)
      return organization.id
    }
    const first = await id()
    expect(await id()).toBe(first)
    homes = [home("acme", [])]
    expect(await id()).not.toBe(first)
  })

  it("are none where no home sends visitors, and stay while a home is away", async () => {
    let homes: readonly VisitingHome[] | "unreachable" = [
      home("mac", []),
      home("old", [], []),
    ]
    const { ports, asked } = visited(() => homes)
    await ports.organization()
    homes = "unreachable"
    expect(await ports.organization()).toBe("unreachable")
    homes = [home("old", [], [])]
    expect(await ports.organization()).toBe("unlinked")
    expect(asked).toEqual([[], ["mac"], ["mac"]])
  })
})
