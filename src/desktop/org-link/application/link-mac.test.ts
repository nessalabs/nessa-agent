import { describe, expect, it, vi } from "vitest"
import {
  NessaRpcError,
  OrganizationErrorCode,
  ProductMethod,
} from "@nessa/client/internal"
import { linkMac, linkedGateway, type OrgLinkPorts } from "./link-mac"

const ORG_METHODS = [
  ProductMethod.OrganizationListKeys,
  ProductMethod.OrganizationAttestGateway,
]

function ports(world: {
  linked: boolean
  connected: readonly {
    gatewayId: string
    organizationId?: string
    methods?: readonly string[]
  }[]
  waiting: readonly string[]
  onKeys?: () => void
  onAttest?: () => void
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
    organizationWaiting: (gatewayId) => world.waiting.includes(gatewayId),
    organization: async (gatewayId) => {
      const found = world.connected.find((each) => each.gatewayId === gatewayId)
      return {
        productSession: {
          principalId: "owner",
          methods: found?.methods ?? ORG_METHODS,
        },
        org: {
          keys: async () => {
            world.onKeys?.()
            if (found?.organizationId === undefined) throw new Error("offline")
            return { organizationId: found.organizationId }
          },
          attestGateway: async () => {
            world.onAttest?.()
            return { statement: "s", untilMs: 1, serverNowMs: 0 }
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
        waiting: [],
      }),
    )
    expect(found).toMatchObject({ gatewayId: "acme-gw", organizationId: "acme" })
  })

  it("is unlinked when the Mac has no link, or the window is signed in to none it is linked to", async () => {
    expect(
      await linkedGateway(ports({ linked: false, connected: [], waiting: ["acme-gw"] })),
    ).toBe("unlinked")
    expect(
      await linkedGateway(
        ports({
          linked: true,
          connected: [{ gatewayId: "other", organizationId: "globex" }],
          waiting: [],
        }),
      ),
    ).toBe("unlinked")
  })

  it("is unreachable while the organization last found may be reached again, and unlinked once the window is signed out of it", async () => {
    expect(
      await linkedGateway(
        ports({ linked: true, connected: [], waiting: ["acme-gw"] }),
        "acme-gw",
      ),
    ).toBe("unreachable")
    expect(
      await linkedGateway(
        ports({ linked: true, connected: [{ gatewayId: "acme-gw" }], waiting: [] }),
        "acme-gw",
      ),
    ).toBe("unreachable")
    expect(
      await linkedGateway(
        ports({ linked: true, connected: [], waiting: ["globex-gw"] }),
        "acme-gw",
      ),
    ).toBe("unlinked")
  })

  it("makes no org.* calls to a gateway whose session does not advertise org attestation", async () => {
    const onKeys = vi.fn()
    const onAttest = vi.fn()
    const env = ports({
      linked: true,
      connected: [{ gatewayId: "stack-gw", organizationId: "acme", methods: [] }],
      waiting: [],
      onKeys,
      onAttest,
    })
    expect(await linkedGateway(env)).toBe("unlinked")
    expect(await linkedGateway(env, "stack-gw")).toBe("unlinked")
    await expect(linkMac(env, "stack-gw")).rejects.toMatchObject({
      code: OrganizationErrorCode.Unavailable,
    })
    await expect(linkMac(env, "stack-gw")).rejects.toBeInstanceOf(NessaRpcError)
    expect(onKeys).not.toHaveBeenCalled()
    expect(onAttest).not.toHaveBeenCalled()
  })
})
