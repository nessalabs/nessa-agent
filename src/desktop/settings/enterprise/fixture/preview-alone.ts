import type { EnterpriseGetResult } from "@nessa/client/internal"
import type { EnterpriseGateway } from "../adapters/enterprise-gateway"

export const own = {
  organizationId: "org-nessa",
  name: "Nessa Labs",
  state: "joined",
  yours: true,
} as const

export const alone: EnterpriseGetResult = {
  enterpriseId: "ent-nessa",
  name: "Nessa Labs",
  ofOne: true,
  role: "admin",
  organizations: [own],
  complete: true,
  view: {
    revision: 18,
    issuedAtMs: 1_765_000_000_000,
    ageMs: 4_000,
    maxAgeMs: 600_000,
    fresh: true,
  },
}

export const aloneGateway: EnterpriseGateway = {
  status: async () => alone,
  rule: async () => ({
    revision: 1,
    chosen: false,
    rule: { listed: true, sharingOut: true, sharingIn: true },
  }),
  setRule: async (revision) => revision + 1,
  leave: async () => {},
}
