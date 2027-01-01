import type { ModelReceipt, ModelRequest } from "../model/model-change"

export interface ModelAnswer<Failure> {
  readonly code: string | undefined
  readonly uncertain: boolean
  readonly failure: Failure
}

export interface ModelChangePort<Failure> {
  held(): boolean
  ask(request: ModelRequest): Promise<ModelReceipt>
  confirmed(receipt: ModelReceipt): void
  readAgain(): Promise<void>
  explain(error: unknown): ModelAnswer<Failure>
}

export type ModelChangeResult<Failure> =
  | { readonly state: "confirmed" }
  | { readonly state: "let-go" }
  | ({
      readonly state: "refused" | "unknown" | "waiting" | "refresh-required"
    } & ModelAnswer<Failure>)

export class OtherModelAnswered extends Error {
  constructor() {
    super("The gateway answered for another model change.")
    this.name = "OtherModelAnswered"
  }
}

export async function makeModelChange<Failure>(
  request: ModelRequest,
  port: ModelChangePort<Failure>,
): Promise<ModelChangeResult<Failure>> {
  try {
    if (!port.held()) return { state: "let-go" }
    const receipt = await port.ask(request)
    if (!port.held()) return { state: "let-go" }
    if (
      receipt.requestId !== request.attempt.requestId ||
      receipt.model !== request.selection.modelId
    )
      throw new OtherModelAnswered()
    port.confirmed(receipt)
  } catch (error) {
    if (!port.held()) return { state: "let-go" }
    const answer = port.explain(error)
    if (answer.code === "turn_running") return { state: "waiting", ...answer }
    return { state: answer.uncertain ? "unknown" : "refused", ...answer }
  }
  if (!port.held()) return { state: "let-go" }
  try {
    await port.readAgain()
  } catch (error) {
    if (!port.held()) return { state: "let-go" }
    return { state: "refresh-required", ...port.explain(error) }
  }
  return port.held() ? { state: "confirmed" } : { state: "let-go" }
}
