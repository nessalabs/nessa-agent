import type { Shown } from "../../../teams"

export type EnterpriseRole = "admin" | "member"

export interface EnterpriseOrganization {
  readonly organizationId: string
  readonly name: string
  readonly state: "joined" | "leaving" | "left"
  readonly yours: boolean
}

export interface EnterpriseStatus {
  readonly name: string
  readonly ofOne: boolean
  readonly role: EnterpriseRole | null
  readonly organizations: readonly EnterpriseOrganization[]
  readonly complete: boolean
  readonly view: {
    readonly revision: number
    readonly ageMs: number
    readonly fresh: boolean
  }
}

export type EnterpriseRefusal = "notConfigured" | "noView"

export type EnterpriseReadFailure =
  | { readonly kind: "refused"; readonly refusal: EnterpriseRefusal }
  | { readonly kind: "failed" }

export type EnterprisePage =
  | { readonly kind: "reading" }
  | { readonly kind: "notConfigured" }
  | { readonly kind: "noView"; readonly retry: () => void }
  | { readonly kind: "failed"; readonly retry: () => void }
  | {
      readonly kind: "ofOne"
      readonly name: string
      readonly role: EnterpriseRole | null
      readonly stale?: () => void
    }
  | {
      readonly kind: "enterprise"
      readonly name: string
      readonly role: EnterpriseRole | null
      readonly view: ViewLine
      readonly revision: number
      readonly organizations: readonly EnterpriseOrganization[]
      readonly complete: boolean
      readonly stale?: () => void
    }

export type ViewLine =
  | { readonly kind: "fresh"; readonly minutes: number }
  | { readonly kind: "old"; readonly minutes: number }

export const statusEvery = 60_000

const minutesOf = (ms: number) => Math.floor(Math.max(0, ms) / 60_000)

export function viewLine(status: EnterpriseStatus): ViewLine {
  const minutes = minutesOf(status.view.ageMs)
  return status.view.fresh ? { kind: "fresh", minutes } : { kind: "old", minutes }
}

const refusedPage: Readonly<
  Record<EnterpriseRefusal, (retry: () => void) => EnterprisePage>
> = {
  notConfigured: () => ({ kind: "notConfigured" }),
  noView: (retry) => ({ kind: "noView", retry }),
}

export function isEnterprise(
  shown: Shown<EnterpriseStatus>,
  failureOf: (error: unknown) => EnterpriseReadFailure,
): boolean {
  if (shown.kind === "read") return !shown.value.ofOne
  if (shown.kind === "reading") return false
  const failure = failureOf(shown.error)
  return failure.kind === "refused" && failure.refusal === "noView"
}

export const mayJoinEnterprise = (shown: Shown<EnterpriseStatus>): boolean =>
  shown.kind === "read" && shown.value.ofOne && shown.value.role === "admin"

export function enterprisePage(
  shown: Shown<EnterpriseStatus>,
  failure: (error: unknown) => EnterpriseReadFailure,
): EnterprisePage {
  if (shown.kind === "reading") return { kind: "reading" }
  if (shown.kind === "failed") {
    const why = failure(shown.error)
    return why.kind === "refused"
      ? refusedPage[why.refusal](shown.retry)
      : { kind: "failed", retry: shown.retry }
  }
  const status = shown.value
  const stale = shown.stale ? { stale: shown.stale.retry } : {}
  if (status.ofOne)
    return { kind: "ofOne", name: status.name, role: status.role, ...stale }
  return {
    kind: "enterprise",
    name: status.name,
    role: status.role,
    view: viewLine(status),
    revision: status.view.revision,
    organizations: status.organizations,
    complete: status.complete,
    ...stale,
  }
}

export const opensPage = (org: EnterpriseOrganization) =>
  org.yours && org.state !== "left"
