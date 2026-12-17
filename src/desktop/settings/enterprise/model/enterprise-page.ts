import type {
  EnterpriseErrorCode,
  EnterpriseOrganization,
  EnterpriseRole,
  EnterpriseStatusResult,
} from "@nessa/client"
import type { Shown } from "../../../teams"

export interface EnterpriseStatusRead {
  readonly status: EnterpriseStatusResult
}

export type EnterpriseReadFailure =
  | { readonly kind: "refused"; readonly code: EnterpriseErrorCode }
  | { readonly kind: "failed" }

export type EnterprisePage =
  | { readonly kind: "reading" }
  | { readonly kind: "notConfigured" }
  | { readonly kind: "noView"; readonly retry: () => void }
  | { readonly kind: "failed"; readonly retry: () => void }
  | {
      readonly kind: "ofOne"
      readonly name: string
      readonly stale?: () => void
    }
  | {
      readonly kind: "enterprise"
      readonly name: string
      readonly role: EnterpriseRole | null
      readonly view: ViewLine
      readonly organizations: readonly EnterpriseOrganization[]
      readonly complete: boolean
      readonly stale?: () => void
    }

export type ViewLine =
  | { readonly kind: "fresh"; readonly minutes: number }
  | { readonly kind: "old"; readonly minutes: number }

export const statusEvery = 60_000

const minutesOf = (ms: number) => Math.floor(Math.max(0, ms) / 60_000)

export function viewLine(status: EnterpriseStatusResult): ViewLine {
  const minutes = minutesOf(status.view.ageMs)
  return status.view.fresh ? { kind: "fresh", minutes } : { kind: "old", minutes }
}

const refusedPage: Readonly<
  Record<EnterpriseErrorCode, (retry: () => void) => EnterprisePage>
> = {
  enterprise_not_configured: () => ({ kind: "notConfigured" }),
  enterprise_unavailable: (retry) => ({ kind: "noView", retry }),
}

export function enterprisePage(
  shown: Shown<EnterpriseStatusResult>,
  failure: (error: unknown) => EnterpriseReadFailure,
): EnterprisePage {
  if (shown.kind === "reading") return { kind: "reading" }
  if (shown.kind === "failed") {
    const why = failure(shown.error)
    return why.kind === "refused"
      ? refusedPage[why.code](shown.retry)
      : { kind: "failed", retry: shown.retry }
  }
  const status = shown.value
  const stale = shown.stale ? { stale: shown.stale.retry } : {}
  if (status.ofOne) return { kind: "ofOne", name: status.name, ...stale }
  return {
    kind: "enterprise",
    name: status.name,
    role: status.role,
    view: viewLine(status),
    organizations: status.organizations,
    complete: status.complete,
    ...stale,
  }
}
