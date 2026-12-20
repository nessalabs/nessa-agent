export type JoinStep<SignIn> =
  | { readonly kind: "address" }
  | { readonly kind: "checking" }
  | {
      readonly kind: "ready"
      readonly signIn: SignIn
      readonly organization: string
      readonly provider: string
    }
  | {
      readonly kind: "waiting"
      readonly signIn: SignIn
      readonly organization: string
      readonly provider: string
      readonly url?: string
    }
  | {
      readonly kind: "adding"
      readonly signIn: SignIn
      readonly organization: string
      readonly provider: string
    }

export type JoinNotice =
  | { readonly kind: "invalid" }
  | { readonly kind: "notOrganization" }
  | { readonly kind: "unreachable" }
  | { readonly kind: "failed"; readonly reason?: string }

export interface JoinState<SignIn> {
  readonly step: JoinStep<SignIn>
  readonly notice?: JoinNotice
}

export type JoinEvent<SignIn> =
  | { readonly type: "edited" }
  | { readonly type: "invalid" }
  | { readonly type: "check" }
  | {
      readonly type: "found"
      readonly signIn: SignIn
      readonly organization: string
      readonly provider: string
    }
  | { readonly type: "notOrganization" }
  | { readonly type: "unreachable" }
  | { readonly type: "signIn" }
  | { readonly type: "opened"; readonly url: string }
  | { readonly type: "signedIn" }
  | { readonly type: "failed"; readonly reason?: string }
  | { readonly type: "back" }

export function joinStart<SignIn>(): JoinState<SignIn> {
  return { step: { kind: "address" } }
}

export function joinStep<SignIn>(
  state: JoinState<SignIn>,
  event: JoinEvent<SignIn>,
): JoinState<SignIn> {
  const { step } = state
  switch (event.type) {
    case "edited":
      return step.kind === "address" && state.notice !== undefined ? { step } : state
    case "invalid":
      return step.kind === "address" ? { step, notice: { kind: "invalid" } } : state
    case "check":
      return step.kind === "address" ? { step: { kind: "checking" } } : state
    case "found":
      return step.kind === "checking"
        ? {
            step: {
              kind: "ready",
              signIn: event.signIn,
              organization: event.organization,
              provider: event.provider,
            },
          }
        : state
    case "notOrganization":
    case "unreachable":
      return step.kind === "checking"
        ? { step: { kind: "address" }, notice: { kind: event.type } }
        : state
    case "signIn":
      return step.kind === "ready"
        ? {
            step: {
              kind: "waiting",
              signIn: step.signIn,
              organization: step.organization,
              provider: step.provider,
            },
          }
        : state
    case "opened":
      return step.kind === "waiting" && step.url === undefined
        ? { step: { ...step, url: event.url } }
        : state
    case "signedIn":
      return step.kind === "waiting" && step.url !== undefined
        ? {
            step: {
              kind: "adding",
              signIn: step.signIn,
              organization: step.organization,
              provider: step.provider,
            },
          }
        : state
    case "failed":
      return step.kind === "waiting" || step.kind === "adding"
        ? { step: readyAgain(step), notice: { kind: "failed", reason: event.reason } }
        : state
    case "back":
      if (step.kind === "checking" || step.kind === "ready")
        return { step: { kind: "address" } }
      if (step.kind === "waiting") return { step: readyAgain(step) }
      return state
  }
}

export function joinCanGoBack(step: JoinStep<unknown>): boolean {
  return step.kind === "checking" || step.kind === "ready" || step.kind === "waiting"
}

function readyAgain<SignIn>(
  step: Extract<JoinStep<SignIn>, { kind: "waiting" | "adding" }>,
): JoinStep<SignIn> {
  return {
    kind: "ready",
    signIn: step.signIn,
    organization: step.organization,
    provider: step.provider,
  }
}
