import { ProductMethod } from "@nessa/client/internal"
import type { OrgLink } from "../ui/org-link-context"

const keys = ["b81c".repeat(16)]

export const sampleOrgLink = {
  ports: {
    mac: async () => ({
      org: {
        linkStatus: async () => ({
          gatewayKey: "a".repeat(64),
          link: {
            organizationId: "acme",
            organizationName: "Acme",
            keys,
            relay: "relay.acme.example.com",
            registeredUntilMs: Number.MAX_SAFE_INTEGER,
            renewFromMs: Number.MAX_SAFE_INTEGER,
          },
        }),
      },
    }),
    organizations: () => [{ gatewayId: "org:acme", label: "Acme" }],
    organizationWaiting: () => false,
    organization: async () => ({
      productSession: {
        principalId: "owner",
        methods: [
          ProductMethod.OrganizationListKeys,
          ProductMethod.OrganizationAttestGateway,
        ],
      },
      org: {
        keys: async () => ({
          organizationId: "acme",
          organizationName: "Acme",
          keys,
          items: keys,
        }),
      },
    }),
    onOrganizations: () => () => {},
    macName: async () => "Studio",
    now: () => 0,
    newId: () => "sample",
  },
  keeper: { ask: () => {} },
} as unknown as OrgLink
