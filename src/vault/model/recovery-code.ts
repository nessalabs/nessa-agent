import type { VaultFailure } from "../application/ports"

export type CodeStep =
  | { readonly kind: "making" }
  | { readonly kind: "failed"; readonly failure: VaultFailure }
  | { readonly kind: "shown"; readonly code: string }
  | {
      readonly kind: "typing"
      readonly code: string
      readonly failure?: VaultFailure
    }
  | { readonly kind: "confirming"; readonly code: string }
  | { readonly kind: "confirmed" }
  | { readonly kind: "unsure"; readonly failure: VaultFailure }

export interface CodeState {
  readonly attempt: number
  readonly step: CodeStep
}

export type CodeEvent =
  | { readonly kind: "made"; readonly attempt: number; readonly code: string }
  | { readonly kind: "refused"; readonly attempt: number; readonly failure: VaultFailure }
  | { readonly kind: "taken"; readonly attempt: number }
  | { readonly kind: "saved" }
  | { readonly kind: "show_again" }
  | { readonly kind: "typed_back" }
  | { readonly kind: "make_again" }

export const makingCode = (attempt = 1): CodeState => ({
  attempt,
  step: { kind: "making" },
})

const codeIsGone: ReadonlySet<VaultFailure> = new Set<VaultFailure>([
  "vault_locked",
  "vault_session_closed",
  "vault_session_owned",
  "vault_forbidden",
  "vault_password_change_needed",
])

export function codeReducer(state: CodeState, event: CodeEvent): CodeState {
  const { attempt, step } = state
  const to = (next: CodeStep): CodeState => ({ attempt, step: next })
  if ("attempt" in event && event.attempt !== attempt) return state
  switch (event.kind) {
    case "made":
      return step.kind === "making" ? to({ kind: "shown", code: event.code }) : state
    case "taken":
      return step.kind === "confirming" ? to({ kind: "confirmed" }) : state
    case "refused":
      if (step.kind === "making") return to({ kind: "failed", failure: event.failure })
      if (step.kind !== "confirming") return state
      if (event.failure === "vault_recovery_code_not_confirmed")
        return to({ kind: "unsure", failure: event.failure })
      return codeIsGone.has(event.failure)
        ? to({ kind: "failed", failure: event.failure })
        : to({ kind: "typing", code: step.code, failure: event.failure })
    case "saved":
      return step.kind === "shown" ? to({ kind: "typing", code: step.code }) : state
    case "show_again":
      return step.kind === "typing" ? to({ kind: "shown", code: step.code }) : state
    case "typed_back":
      return step.kind === "typing" ? to({ kind: "confirming", code: step.code }) : state
    case "make_again":
      return step.kind === "failed" || step.kind === "unsure"
        ? makingCode(attempt + 1)
        : state
  }
}
