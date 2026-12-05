import { describe, expect, it } from "vitest"
import { linkedGateway, type OrgLinkPorts } from "./link-mac"

function ports(world: {
  linked: boolean
  connected: readonly { gatewayId: string; organizationId?: string }[]
  waiting: boolean
}): OrgLinkPorts {
  return {
    mac: async () =>
      ({
        org: {
          linkStatus: async () => ({
            gatewayKey: "k",
            ...(world.linked
              ? {
                  link: {
                    organizationId: "acme",
                    organizationName: "Acme",
                    keys: [],
                    registeredUntilMs: 1,
                    renewFromMs: 0,
                  },
                }
              : {}),
          }),
        },
      }) as unknown as Awaited<ReturnType<OrgLinkPorts["mac"]>>,
    organizations: () =>
      world.connected.map(({ gatewayId }) => ({ gatewayId, label: gatewayId })),
    organizationsWaiting: () => world.waiting,
    organization: async (gatewayId) => {
      const found = world.connected.find((each) => each.gatewayId === gatewayId)
      return {
        org: {
          keys: async () => {
            if (found?.organizationId === undefined) throw new Error("offline")
            return { organizationId: found.organizationId }
          },
        },
      } as unknown as Awaited<ReturnType<OrgLinkPorts["organization"]>>
    },
    onOrganizations: () => () => {},
    macName: async () => "Mac",
    now: () => 0,
    newId: () => "id",
  }
}

describe("the organization the Mac is linked to", () => {
  it("is the one the window is connected to under the link's id", async () => {
    const found = await linkedGateway(
      ports({
        linked: true,
        connected: [
          { gatewayId: "other", organizationId: "globex" },
          { gatewayId: "acme-gw", organizationId: "acme" },
        ],
        waiting: false,
      }),
    )
    expect(found).toMatchObject({ gatewayId: "acme-gw", organizationId: "acme" })
  })

  it("is unlinked when the Mac has no link, or the window is signed in to none it is linked to", async () => {
    expect(
      await linkedGateway(ports({ linked: false, connected: [], waiting: true })),
    ).toBe("unlinked")
    expect(
      await linkedGateway(
        ports({
          linked: true,
          connected: [{ gatewayId: "other", organizationId: "globex" }],
          waiting: false,
        }),
      ),
    ).toBe("unlinked")
  })

  it("is unreachable while an organization the window is signed in to may be the one and can't be asked", async () => {
    expect(
      await linkedGateway(ports({ linked: true, connected: [], waiting: true })),
    ).toBe("unreachable")
    expect(
      await linkedGateway(
        ports({ linked: true, connected: [{ gatewayId: "acme-gw" }], waiting: false }),
      ),
    ).toBe("unreachable")
  })
})
