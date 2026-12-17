import {
  enterpriseRefusal,
  type EnterpriseApi,
  type EnterpriseStatusResult,
} from "@nessa/client"
import type { EnterpriseReadFailure } from "../model/enterprise-page"

export interface EnterpriseClient {
  readonly enterprise: EnterpriseApi
}

export interface EnterpriseGateway {
  status(): Promise<EnterpriseStatusResult>
}

export function enterpriseFailure(error: unknown): EnterpriseReadFailure {
  const code = enterpriseRefusal(error)
  return code ? { kind: "refused", code } : { kind: "failed" }
}

export function enterpriseGateway({
  connected,
}: {
  connected: () => Promise<EnterpriseClient>
}): EnterpriseGateway {
  return {
    async status() {
      const { enterprise } = await connected()
      return enterprise.status()
    },
  }
}
