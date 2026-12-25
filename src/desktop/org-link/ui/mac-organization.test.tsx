// @vitest-environment jsdom
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeEach, expect, it, vi } from "vitest"
import { ProductMethod } from "@nessa/client/internal"
import { changeFeatures } from "../../app-mode"
import type { OrgLinkPorts } from "../application/link-mac"
import { MacOrganization } from "./mac-organization"
import { OrgLinkProvider, useMacLinkStatus } from "./org-link-context"

;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true

let root: Root
let container: HTMLDivElement

beforeEach(() => {
  changeFeatures({ kind: "mode", mode: "advanced" })
  container = document.createElement("div")
  document.body.append(container)
  root = createRoot(container)
})

afterEach(() => {
  act(() => root.unmount())
  container.remove()
  changeFeatures({ kind: "mode", mode: "simple" })
  vi.restoreAllMocks()
})

function buildPorts(options: {
  readonly methods: readonly string[]
  readonly onKeys: () => void
  readonly linked?: boolean
}): OrgLinkPorts {
  return {
    mac: async () =>
      ({
        org: {
          linkStatus: async () => ({
            gatewayKey: "a".repeat(64),
            ...(options.linked
              ? {
                  link: {
                    organizationId: "acme",
                    organizationName: "Acme",
                    keys: ["b".repeat(64)],
                    registeredUntilMs: 100,
                    renewFromMs: 50,
                  },
                }
              : {}),
          }),
        },
      }) as unknown as Awaited<ReturnType<OrgLinkPorts["mac"]>>,
    organizations: () => [{ gatewayId: "org-gw", label: "team.example.com" }],
    organizationWaiting: () => false,
    organization: async () =>
      ({
        productSession: {
          principalId: "owner",
          methods: options.methods,
        },
        org: {
          keys: async () => {
            options.onKeys()
            return {
              organizationId: "acme",
              organizationName: "Acme",
              keys: ["b".repeat(64)],
            }
          },
          attestGateway: async () => ({ statement: "s", untilMs: 1, serverNowMs: 0 }),
        },
        shares: {
          sentOffers: async () => ({ offers: [] }),
          offer: async () => ({ offerId: "o1" }),
          offerRevoke: async () => {},
          candidates: async () => ({ people: [], teams: [], complete: true }),
        },
      }) as unknown as Awaited<ReturnType<OrgLinkPorts["organization"]>>,
    onOrganizations: () => () => {},
    macName: async () => "Mac",
    now: () => 0,
    newId: () => "id",
  }
}

async function flush() {
  for (let i = 0; i < 4; i += 1) {
    await act(async () => {
      await Promise.resolve()
    })
  }
}

it("makes no organization.listKeys call when the joined organization gateway does not advertise org attestation", async () => {
  const onKeys = vi.fn()
  const ports = buildPorts({ methods: ["sessions.list"], onKeys })
  await act(async () => {
    root.render(
      <OrgLinkProvider
        orgLink={{
          ports,
          keeper: { ask: vi.fn(), settled: async () => {}, stop: vi.fn() },
        }}
      >
        <MacOrganization />
      </OrgLinkProvider>,
    )
  })
  await flush()
  expect(onKeys).not.toHaveBeenCalled()
  expect(container.querySelector("[data-mac-organization]")).toBeNull()
})

it("keeps Unlink available without calling organization.listKeys when a linked Mac connects to a gateway without org attestation", async () => {
  const onKeys = vi.fn()
  const ports = buildPorts({ methods: ["sessions.list"], onKeys, linked: true })
  await act(async () => {
    root.render(
      <OrgLinkProvider
        orgLink={{
          ports,
          keeper: { ask: vi.fn(), settled: async () => {}, stop: vi.fn() },
        }}
      >
        <MacOrganization />
      </OrgLinkProvider>,
    )
  })
  await flush()
  expect(onKeys).not.toHaveBeenCalled()
  expect(container.querySelector("[data-mac-organization='linked']")).not.toBeNull()
  expect(container.textContent).toContain("Unlink")
})

it("reads organization.listKeys and offers linking when the organization gateway advertises org attestation", async () => {
  const onKeys = vi.fn()
  const ports = buildPorts({
    methods: [
      ProductMethod.OrganizationListKeys,
      ProductMethod.OrganizationAttestGateway,
    ],
    onKeys,
  })
  await act(async () => {
    root.render(
      <OrgLinkProvider
        orgLink={{
          ports,
          keeper: { ask: vi.fn(), settled: async () => {}, stop: vi.fn() },
        }}
      >
        <MacOrganization />
      </OrgLinkProvider>,
    )
  })
  await flush()
  expect(onKeys).toHaveBeenCalledTimes(1)
  expect(container.querySelector("[data-mac-organization='unlinked']")).not.toBeNull()
  expect(container.textContent).toContain("Acme")
})

it("ignores stale organization.getLink responses when a newer reread resolves first", async () => {
  const resolvers: Array<
    (value: {
      gatewayKey: string
      link?: {
        organizationId: string
        organizationName: string
        keys: string[]
        registeredUntilMs: number
        renewFromMs: number
      }
    }) => void
  > = []
  const ports = {
    ...buildPorts({ methods: [], onKeys: () => {} }),
    mac: async () =>
      ({
        org: {
          linkStatus: () =>
            new Promise((resolve) => {
              resolvers.push(resolve)
            }),
        },
      }) as unknown as Awaited<ReturnType<OrgLinkPorts["mac"]>>,
  }
  let latest!: ReturnType<typeof useMacLinkStatus>
  function Probe() {
    latest = useMacLinkStatus()
    return <span data-org-name={latest.link?.organizationName ?? "none"} />
  }
  await act(async () => {
    root.render(
      <OrgLinkProvider
        orgLink={{
          ports,
          keeper: { ask: vi.fn(), settled: async () => {}, stop: vi.fn() },
        }}
      >
        <Probe />
      </OrgLinkProvider>,
    )
  })
  await flush()
  expect(resolvers).toHaveLength(1)

  act(() => latest.reread())
  await flush()
  expect(resolvers).toHaveLength(2)

  resolvers[1]?.({ gatewayKey: "a".repeat(64) })
  await flush()
  expect(latest.link).toBeUndefined()

  resolvers[0]?.({
    gatewayKey: "a".repeat(64),
    link: {
      organizationId: "acme",
      organizationName: "Acme",
      keys: ["b".repeat(64)],
      registeredUntilMs: 100,
      renewFromMs: 50,
    },
  })
  await flush()
  expect(latest.link).toBeUndefined()
})

it("retries a failed initial linkStatus read when MacOrganization remounts", async () => {
  let attempt = 0
  const linkStatus = vi.fn(async () => {
    attempt += 1
    if (attempt === 1) {
      throw new Error("gateway temporarily unreachable")
    }
    return {
      gatewayKey: "a".repeat(64),
      link: {
        organizationId: "acme",
        organizationName: "Acme",
        keys: ["b".repeat(64)],
        registeredUntilMs: 100,
        renewFromMs: 50,
      },
    }
  })
  const ports: OrgLinkPorts = {
    ...buildPorts({ methods: [], onKeys: () => {} }),
    mac: async () =>
      ({
        org: { linkStatus },
      }) as unknown as Awaited<ReturnType<OrgLinkPorts["mac"]>>,
  }
  const orgLink = {
    ports,
    keeper: { ask: vi.fn(), settled: async () => {}, stop: vi.fn() },
  }

  await act(async () => {
    root.render(<OrgLinkProvider orgLink={orgLink}>{null}</OrgLinkProvider>)
  })
  await flush()
  expect(linkStatus).toHaveBeenCalledTimes(1)
  expect(container.querySelector("[data-mac-organization]")).toBeNull()

  await act(async () => {
    root.render(
      <OrgLinkProvider orgLink={orgLink}>
        <MacOrganization />
      </OrgLinkProvider>,
    )
  })
  await flush()
  expect(linkStatus).toHaveBeenCalledTimes(2)
  expect(container.querySelector("[data-mac-organization='linked']")).not.toBeNull()
  expect(container.textContent).toContain("Acme")
})
