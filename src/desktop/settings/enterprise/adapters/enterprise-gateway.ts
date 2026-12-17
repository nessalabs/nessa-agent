import {
  enterpriseRefusal,
  type EnterpriseApi,
  type EnterpriseErrorCode,
} from "@nessa/client"
import type {
  EnterpriseReadFailure,
  EnterpriseRefusal,
  EnterpriseStatus,
} from "../model/enterprise-page"

export interface EnterpriseClient {
  readonly enterprise: EnterpriseApi
}

export interface EnterpriseGateway {
  status(): Promise<EnterpriseStatus>
}

const refusals: Readonly<Partial<Record<EnterpriseErrorCode, EnterpriseRefusal>>> = {
  enterprise_not_configured: "notConfigured",
  enterprise_unavailable: "noView",
}

export function enterpriseFailure(error: unknown): EnterpriseReadFailure {
  const code = enterpriseRefusal(error)
  const refusal = code === undefined ? undefined : refusals[code]
  return refusal ? { kind: "refused", refusal } : { kind: "failed" }
}

export function enterpriseGateway({
  connected,
}: {
  connected: () => Promise<EnterpriseClient>
}): EnterpriseGateway {
  return {
    async status() {
      const { enterprise } = await connected()
      const status = await enterprise.status()
      return {
        name: status.name,
        ofOne: status.ofOne,
        role: status.role,
        organizations: status.organizations.map((organization) => ({
          organizationId: organization.organizationId,
          name: organization.name,
          state: organization.state,
          yours: organization.yours,
        })),
        complete: status.complete,
        view: { ageMs: status.view.ageMs, fresh: status.view.fresh },
      }
    },
  }
}
