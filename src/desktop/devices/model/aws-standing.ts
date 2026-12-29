export type AwsStep =
  | "looking"
  | "foreign"
  | "offering"
  | "planning"
  | "shown"
  | "executing"
  | "following"
  | "protecting"
  | "verifying"
  | "removable"
  | "removing"
  | "ready"
  | "undone"
  | "notServing"

export interface AwsSetupView {
  readonly step: AwsStep
  readonly offer?: "create" | "update"
  readonly release: string
  readonly trouble?: object
}

export function awsStopped(view: AwsSetupView | undefined): boolean {
  return view?.trouble !== undefined && working(view)
}

export function awsMoving(view: AwsSetupView | undefined): boolean {
  return view !== undefined && view.trouble === undefined && working(view)
}

function working(view: AwsSetupView): boolean {
  switch (view.step) {
    case "looking":
    case "planning":
    case "executing":
    case "following":
    case "protecting":
    case "verifying":
    case "removing":
      return true
    default:
      return false
  }
}

export interface AwsTile {
  readonly said: string
  readonly status: "online" | "offline" | "ready"
  readonly kind: string
}

export function awsTile(
  view: AwsSetupView & { readonly profile: string; readonly region: string },
): AwsTile {
  const kind = `${view.profile} · ${view.region}`
  if (awsStopped(view)) return { said: "Stopped", status: "offline", kind }
  if (awsMoving(view))
    return {
      said: view.step === "removing" ? "Removing" : "Setting up",
      status: "online",
      kind,
    }
  if (view.step === "ready") return { said: "Ready", status: "ready", kind }
  if (view.step === "notServing")
    return { said: "Not answering", status: "offline", kind }
  return { said: "Waiting for you", status: "offline", kind }
}
