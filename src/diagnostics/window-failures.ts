export interface WindowFailure {
  readonly message: string
  readonly details: string
}

export type RecordWindowFailure = (failure: WindowFailure) => Promise<void>

const MOST_KINDS = 50
const MOST_CAUSES = 5
const PLACE =
  /^(?:\s+at (?:async )?(?:.*\()?|[^@]*@)(?:tauri|https?):\/\/[^\s/?#]+(\/[\w@./-]+\.(?:js|mjs|ts|tsx))(?:\?[^\s:]*)?(:\d+:\d+)\)?$/
const NAME = /^[A-Za-z]{1,60}$/

export function wordlessFailure(value: unknown): WindowFailure {
  const lines: string[] = []
  const seen = new Set<unknown>()
  let error = value
  while (error instanceof Error && !seen.has(error) && seen.size < MOST_CAUSES) {
    if (seen.size > 0) lines.push(`Caused by: ${nameOf(error)}`)
    seen.add(error)
    const places = placesOf(error).join("\n")
    if (places && !lines.includes(places)) lines.push(places)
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

function placesOf(error: Error): string[] {
  const stack = typeof error.stack === "string" ? error.stack : ""
  const words = `${error.name}: ${error.message}`
  const told = stack.startsWith(words) ? stack.slice(words.length) : stack
  return told.split("\n").flatMap((line) => {
    const place = PLACE.exec(line)
    return place ? [`${place[1]}${place[2]}`] : []
  })
}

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
    void record(failure).catch((cause: unknown) =>
      console.error("[nessa] the host did not keep the window failure", cause),
    )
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
