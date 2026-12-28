export type Refused = "mistyped" | "gone" | "unsure"

export type CodeStep<Failure> =
  | { readonly kind: "making" }
  | { readonly kind: "failed"; readonly failure: Failure }
  | { readonly kind: "shown"; readonly code: string }
  | {
      readonly kind: "typing"
      readonly code: string
      readonly failure?: Failure
    }
  | { readonly kind: "confirming"; readonly code: string }
  | { readonly kind: "confirmed" }
  | { readonly kind: "unsure"; readonly failure: Failure }

export interface CodeState<Failure> {
  readonly attempt: number
  readonly step: CodeStep<Failure>
}

export type CodeEvent<Failure> =
  | { readonly kind: "made"; readonly attempt: number; readonly code: string }
  | {
      readonly kind: "refused"
      readonly attempt: number
      readonly means: Refused
      readonly failure: Failure
    }
  | { readonly kind: "taken"; readonly attempt: number }
  | { readonly kind: "saved" }
  | { readonly kind: "show_again" }
  | { readonly kind: "typed_back" }
  | { readonly kind: "make_again" }

export const makingCode = <Failure>(attempt = 1): CodeState<Failure> => ({
  attempt,
  step: { kind: "making" },
})

export function codeReducer<Failure>(
  state: CodeState<Failure>,
  event: CodeEvent<Failure>,
): CodeState<Failure> {
  const { attempt, step } = state
  const to = (next: CodeStep<Failure>): CodeState<Failure> => ({ attempt, step: next })
  if ("attempt" in event && event.attempt !== attempt) return state
  switch (event.kind) {
    case "made":
      return step.kind === "making" ? to({ kind: "shown", code: event.code }) : state
    case "taken":
      return step.kind === "confirming" ? to({ kind: "confirmed" }) : state
    case "refused":
      if (step.kind === "making") return to({ kind: "failed", failure: event.failure })
      if (step.kind !== "confirming") return state
      return to(refusedStep(step.code, event.means, event.failure))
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

function refusedStep<Failure>(
  code: string,
  means: Refused,
  failure: Failure,
): CodeStep<Failure> {
  switch (means) {
    case "mistyped":
      return { kind: "typing", code, failure }
    case "gone":
      return { kind: "failed", failure }
    case "unsure":
      return { kind: "unsure", failure }
  }
}
