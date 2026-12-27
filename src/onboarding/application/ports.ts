import type {
  AgentId,
  AgentReadinessFailure,
  AgentReadinessReport,
} from "../model/onboarding"

export type AgentReadinessAnswer =
  | { readonly ok: true; readonly agents: AgentReadinessReport }
  | { readonly ok: false; readonly reason: AgentReadinessFailure }

export interface AgentReadinessSource {
  read(): Promise<AgentReadinessAnswer>
}

export type ApiKeyAgent = AgentId

export type AgentApiKeySave =
  { readonly status: "saved" } | { readonly status: "saved-audit-failed" }

export type AgentApiKeyAuditStatus = "recorded" | "failed" | "unknown"

export type AgentApiKeySaveRejectionReason =
  | "untrusted-caller"
  | "unsupported-agent"
  | "invalid-credential"
  | "store-unavailable"
  | "audit-unavailable"

export type AgentApiKeySaveRejection =
  | { readonly reason: Exclude<AgentApiKeySaveRejectionReason, "invalid-credential"> }
  | {
      readonly reason: "invalid-credential"
      readonly auditStatus: Exclude<AgentApiKeyAuditStatus, "unknown">
    }

export class AgentApiKeySaveRejected extends Error {
  constructor(readonly rejection: AgentApiKeySaveRejection) {
    super("The native credential save was refused")
    this.name = "AgentApiKeySaveRejected"
  }

  get reason() {
    return this.rejection.reason
  }

  get auditStatus() {
    return this.rejection.reason === "invalid-credential"
      ? this.rejection.auditStatus
      : undefined
  }
}

export class AgentApiKeySaveUncertain extends Error {
  constructor(readonly auditStatus: AgentApiKeyAuditStatus) {
    super("The native credential save outcome is uncertain")
    this.name = "AgentApiKeySaveUncertain"
  }
}

export interface AgentApiKeySink {
  save(agent: ApiKeyAgent, key: string): Promise<AgentApiKeySave>
}
