import type { HeldChange } from "../../../cloud/model/held"
import { refusalWords } from "../refusal-words"

export function isBusy({ kind }: HeldChange<unknown>): boolean {
  return kind === "sending" || kind === "confirming"
}

export function pressWords(change: HeldChange<unknown>): string | undefined {
  return change.kind === "refused" || change.kind === "unsure"
    ? refusalWords(change.refusal)
    : undefined
}

export function PressNote<C>({
  change,
  press,
}: {
  change: HeldChange<C>
  press?: (change: C) => void
}) {
  return (
    <p className="building-note" role="status">
      {pressWords(change)}
      {change.kind === "unsure" && press ? (
        <>
          {" "}
          <button
            type="button"
            className="building-text"
            data-strong=""
            onClick={() => press(change.change)}
          >
            Try again
          </button>
        </>
      ) : null}
    </p>
  )
}
