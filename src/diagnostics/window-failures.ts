export interface WindowFailure {
  readonly message: string
  readonly details: string
}

export type RecordWindowFailure = (failure: WindowFailure) => Promise<void>

const MOST_KINDS = 50
const MOST_CAUSES = 5
const FRAME = /^\s*(?:at .+|[^\s@]*@.+):\d+:\d+\)?$/
const NAME = /^[A-Za-z]{1,60}$/

/** An error's name and its places in the program, without its words: they can hold what the page was showing. */
export function wordlessFailure(value: unknown): WindowFailure {
  const lines: string[] = []
  const seen = new Set<unknown>()
  let error = value
  while (error instanceof Error && !seen.has(error) && seen.size < MOST_CAUSES) {
    if (seen.size > 0) lines.push(`Caused by: ${nameOf(error)}`)
    seen.add(error)
    const frames = framesOf(error).join("\n")
    if (frames && !lines.includes(frames)) lines.push(frames)
    if ("surface" in error && typeof error.surface === "string")
      lines.push(`Loading: ${error.surface}`)
    if ("components" in error && typeof error.components === "string")
      lines.push(`Drawn in: ${error.components}`)
    error = error.cause
  }
  return { message: nameOf(value), details: lines.join("\n") }
}

function nameOf(value: unknown): string {
  if (!(value instanceof Error)) return `thrown ${typeof value}`
  return NAME.test(value.name) ? value.name : "Error"
}

function framesOf(error: Error): string[] {
  const stack = typeof error.stack === "string" ? error.stack : ""
  const words = `${error.name}: ${error.message}`
  const told = stack.startsWith(words)
    ? stack.slice(words.length)
    : error.message
      ? stack.split(error.message).join("")
      : stack
  return told.split("\n").filter((line) => FRAME.test(line))
}

/** Records each kind of failure nothing in the window handled, once. */
export function recordWindowFailures(
  target: Pick<Window, "addEventListener" | "removeEventListener">,
  record: RecordWindowFailure,
): () => void {
  const told = new Set<string>()
  const tell = (value: unknown) => {
    const failure = wordlessFailure(value)
    const kind = `${failure.message}\n${failure.details}`
    if (told.has(kind) || told.size >= MOST_KINDS) return
    told.add(kind)
    void record(failure).catch(() => {})
  }
  const onError = ({ error }: ErrorEvent) => {
    if (error !== undefined && error !== null) tell(error)
  }
  const onRejection = ({ reason }: PromiseRejectionEvent) => tell(reason)
  target.addEventListener("error", onError)
  target.addEventListener("unhandledrejection", onRejection)
  return () => {
    target.removeEventListener("error", onError)
    target.removeEventListener("unhandledrejection", onRejection)
  }
}
