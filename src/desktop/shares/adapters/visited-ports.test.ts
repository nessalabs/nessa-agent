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

function visited(homes: () => readonly VisitingHome[], away = () => false) {
  const asked: (readonly string[])[] = []
  const ports = visitedPorts({
    homes: async (last) => {
      asked.push(last)
      return { homes: homes(), complete: !away() }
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
    expect(await organization.offers()).toEqual({
      items: [
        { gatewayKey: "globex", title: "GLOBEX" },
        { gatewayKey: "initech", title: "INITECH" },
      ],
      complete: true,
    })
  })

  it("[VISIT-017|test|unread-home-ends-nothing] keep going through the homes that answer while another is away", async () => {
    const { ports } = visited(
      () => [home("acme", ["globex"])],
      () => true,
    )
    const organization = await ports.organization()
    if (typeof organization === "string") throw new Error(organization)
    expect(await organization.offers()).toEqual({
      items: [{ gatewayKey: "globex", title: "GLOBEX" }],
      complete: false,
    })
  })

  it("are none where no home sends visitors, and stay while a home is away", async () => {
    let homes: readonly VisitingHome[] = [home("mac", []), home("old", [], [])]
    let away = false
    const { ports, asked } = visited(
      () => homes,
      () => away,
    )
    await ports.organization()
    homes = []
    away = true
    expect(await ports.organization()).toBe("unreachable")
    homes = [home("old", [], [])]
    away = false
    expect(await ports.organization()).toBe("unlinked")
    expect(asked).toEqual([[], ["mac"], ["mac"]])
  })
})
