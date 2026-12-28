import {
  AwayKeyErrorCode,
  BudgetErrorCode,
  ProjectErrorCode,
  ComputeErrorCode,
  ConnectorErrorCode,
  EnterpriseErrorCode,
  GithubErrorCode,
  GroupErrorCode,
  IssueErrorCode,
  ModelAccountErrorCode,
  OrganizationErrorCode,
  OrganizationLinkErrorCode,
  PairingErrorCode,
  PersonErrorCode,
  ProfileErrorCode,
  SecretErrorCode,
  VoiceErrorCode,
} from "../generated/product.js"
import { refusalAmong, refusalDetails } from "./refusal-code.js"

const AnyMethodRefusalCode = {
  Forbidden: "not_allowed",
  Unauthorized: "not_signed_in",
  InvalidRequest: "invalid_request",
  TemporarilyUnavailable: "busy",
} as const

export const AwayKeyRefusalCode = {
  ...AwayKeyErrorCode,
  ...AnyMethodRefusalCode,
} as const
export type AwayKeyRefusalCode =
  (typeof AwayKeyRefusalCode)[keyof typeof AwayKeyRefusalCode]

export const ComputeRefusalCode = {
  ...ComputeErrorCode,
  ...AnyMethodRefusalCode,
  ResponseTooLarge: "too_large",
} as const
export type ComputeRefusalCode =
  (typeof ComputeRefusalCode)[keyof typeof ComputeRefusalCode]

export function computeReason(cause: unknown): string | undefined {
  const details = refusalDetails(cause)
  if (typeof details !== "object" || details === null || !("reason" in details)) return
  return typeof details.reason === "string" && details.reason ? details.reason : undefined
}

export const GithubRefusalCode = { ...GithubErrorCode, ...AnyMethodRefusalCode } as const
export type GithubRefusalCode = (typeof GithubRefusalCode)[keyof typeof GithubRefusalCode]

export const PairingRefusalCode = {
  ...PairingErrorCode,
  ...AnyMethodRefusalCode,
} as const
export type PairingRefusalCode =
  (typeof PairingRefusalCode)[keyof typeof PairingRefusalCode]

export const SecretRefusalCode = { ...SecretErrorCode, ...AnyMethodRefusalCode } as const
export type SecretRefusalCode = (typeof SecretRefusalCode)[keyof typeof SecretRefusalCode]

export const VoiceRefusalCode = {
  ...VoiceErrorCode,
  ...AnyMethodRefusalCode,
  SessionNotFound: "session_not_found",
} as const
export type VoiceRefusalCode = (typeof VoiceRefusalCode)[keyof typeof VoiceRefusalCode]

export const budgetRefusal = refusalAmong(BudgetErrorCode)
export const channelRefusal = refusalAmong(ProjectErrorCode)
export const enterpriseRefusal = refusalAmong(EnterpriseErrorCode)
export const groupRefusal = refusalAmong(GroupErrorCode)
export const issueRefusal = refusalAmong(IssueErrorCode)
export const modelAccountRefusal = refusalAmong(ModelAccountErrorCode)
export const orgLinkRefusal = refusalAmong(OrganizationLinkErrorCode)
export const orgRefusal = refusalAmong(OrganizationErrorCode)
export const personRefusal = refusalAmong(PersonErrorCode)
export const teamRefusal = refusalAmong({ ...ProfileErrorCode, ...ConnectorErrorCode })
