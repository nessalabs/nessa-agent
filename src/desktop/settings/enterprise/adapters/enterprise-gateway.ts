import {
  enterpriseRefusal,
  NessaRpcError,
  type EnterpriseApi,
  type EnterpriseErrorCode,
  type EnterpriseLeaveErrorCode,
  type OrgPolicyErrorCode,
} from "@nessa/client/internal"
import type { LeaveRefusal, OrgRule, OrgRuleRead, RuleRefusal } from "../model/org-edit"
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
  rule(): Promise<OrgRuleRead>
  setRule(revision: number, rule: OrgRule): Promise<number>
  leave(): Promise<void>
}

const ruleCodes: Readonly<Record<OrgPolicyErrorCode | "forbidden", RuleRefusal>> = {
  invalid_request: "failed",
  revision_conflict: "conflict",
  org_policy_capacity: "capacity",
  org_policy_unavailable: "unavailable",
  forbidden: "forbidden",
}

const leaveCodes: Readonly<
  Record<EnterpriseLeaveErrorCode | EnterpriseErrorCode | "forbidden", LeaveRefusal>
> = {
  enterprise_of_one: "ofOne",
  enterprise_refused: "refused",
  enterprise_publication_too_large: "tooLarge",
  enterprise_unavailable: "unavailable",
  enterprise_not_configured: "unavailable",
  forbidden: "forbidden",
}

function coded<K extends string, T extends string>(
  table: Readonly<Record<K, T>>,
  error: unknown,
): T | undefined {
  return error instanceof NessaRpcError && Object.hasOwn(table, error.code)
    ? table[error.code as K]
    : undefined
}

export const ruleFailure = (error: unknown): RuleRefusal =>
  coded(ruleCodes, error) ?? "failed"

export const leaveFailure = (error: unknown): LeaveRefusal =>
  coded(leaveCodes, error) ?? "failed"

const refusals: Readonly<Record<EnterpriseErrorCode, EnterpriseRefusal>> = {
  enterprise_not_configured: "notConfigured",
  enterprise_unavailable: "noView",
}

export function enterpriseFailure(error: unknown): EnterpriseReadFailure {
  const code = enterpriseRefusal(error)
  return code ? { kind: "refused", refusal: refusals[code] } : { kind: "failed" }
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
        view: {
          revision: status.view.revision,
          ageMs: status.view.ageMs,
          fresh: status.view.fresh,
        },
      }
    },
    async rule() {
      const { enterprise } = await connected()
      const read = await enterprise.policy()
      return {
        revision: read.revision,
        chosen: read.chosen,
        rule: {
          listed: read.rule.directory === "listed",
          sharingOut: read.rule.sharingOut,
          sharingIn: read.rule.sharingIn,
        },
      }
    },
    async setRule(revision, rule) {
      const { enterprise } = await connected()
      const saved = await enterprise.setPolicy({
        revision,
        rule: {
          directory: rule.listed ? "listed" : "hidden",
          sharingOut: rule.sharingOut,
          sharingIn: rule.sharingIn,
        },
      })
      return saved.revision
    },
    async leave() {
      const { enterprise } = await connected()
      await enterprise.leave()
    },
  }
}
