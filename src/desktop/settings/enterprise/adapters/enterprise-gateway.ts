import {
  enterpriseRefusal,
  refusalCode,
  type ClientGroups,
  type EnterpriseErrorCode,
  type EnterpriseLeaveErrorCode,
  type OrganizationPolicyErrorCode,
} from "@nessa/client/internal"
import type { LeaveRefusal, OrgRule, OrgRuleRead, RuleRefusal } from "../model/org-edit"
import type {
  EnterpriseReadFailure,
  EnterpriseRefusal,
  EnterpriseStatus,
} from "../model/enterprise-page"

export type EnterpriseCalls = Pick<ClientGroups, "organization">

export interface EnterpriseGateway {
  status(): Promise<EnterpriseStatus>
  rule(): Promise<OrgRuleRead>
  setRule(revision: number, rule: OrgRule): Promise<number>
  leave(): Promise<void>
}

const ruleCodes: Readonly<
  Record<OrganizationPolicyErrorCode | "not_allowed", RuleRefusal>
> = {
  invalid_request: "failed",
  revision_moved: "conflict",
  organization_policy_limit_reached: "capacity",
  unavailable: "unavailable",
  not_allowed: "not_allowed",
}

const leaveCodes: Readonly<
  Record<EnterpriseLeaveErrorCode | EnterpriseErrorCode | "not_allowed", LeaveRefusal>
> = {
  enterprise_of_one: "ofOne",
  enterprise_refused: "refused",
  enterprise_publication_too_large: "tooLarge",
  unavailable: "unavailable",
  not_supported: "unavailable",
  not_allowed: "not_allowed",
}

function coded<K extends string, T extends string>(
  table: Readonly<Record<K, T>>,
  error: unknown,
): T | undefined {
  const code = refusalCode(error)
  return code !== undefined && Object.hasOwn(table, code) ? table[code as K] : undefined
}

export const ruleFailure = (error: unknown): RuleRefusal =>
  coded(ruleCodes, error) ?? "failed"

export const leaveFailure = (error: unknown): LeaveRefusal =>
  coded(leaveCodes, error) ?? "failed"

const refusals: Readonly<Record<EnterpriseErrorCode, EnterpriseRefusal>> = {
  not_supported: "notConfigured",
  unavailable: "noView",
}

export function enterpriseFailure(error: unknown): EnterpriseReadFailure {
  const code = enterpriseRefusal(error)
  return code ? { kind: "refused", refusal: refusals[code] } : { kind: "failed" }
}

export function enterpriseGateway({
  connected,
}: {
  connected: () => Promise<EnterpriseCalls>
}): EnterpriseGateway {
  return {
    async status() {
      const { organization } = await connected()
      const status = await organization.getEnterprise()
      return {
        name: status.name,
        ofOne: status.ofOne,
        role: status.role,
        organizations: status.organizations.map((each) => ({
          organizationId: each.organizationId,
          name: each.name,
          state: each.state,
          yours: each.yours,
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
      const { organization } = await connected()
      const read = await organization.getPolicy()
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
      const { organization } = await connected()
      const saved = await organization.setPolicy({
        ifRevision: revision,
        rule: {
          directory: rule.listed ? "listed" : "hidden",
          sharingOut: rule.sharingOut,
          sharingIn: rule.sharingIn,
        },
      })
      return saved.revision
    },
    async leave() {
      const { organization } = await connected()
      await organization.leaveEnterprise()
    },
  }
}
