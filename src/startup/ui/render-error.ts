export function componentsOf(info: { componentStack?: string | null }): string {
  return (info.componentStack ?? "")
    .split("\n")
    .map(
      (line) =>
        line
          .trim()
          .replace(/^at (new )?/, "")
          .split(/[ @]/)[0],
    )
    .filter((name) => name && !name.includes("://"))
    .slice(0, 10)
    .join(" < ")
}

export function describeRenderError(
  error: unknown,
  info: { componentStack?: string | null },
): string {
  const message =
    error instanceof Error
      ? `${error.name}: ${error.message.split("\n")[0]}`
      : String(error)
  const where = componentsOf(info)
  return where ? `${message} (in ${where})` : message
}

export function reportWithComponents(error: unknown, info: { componentStack?: string }) {
  const where = componentsOf(info)
  if (!where || !(error instanceof Error)) return reportError(error)
  const message = error.message.split("\n")[0]
  const named = new Error(`${message} (in ${where})`, { cause: error })
  named.name = error.name
  Object.assign(named, { components: where })
  const stack = error.stack ?? ""
  const header = Error.prototype.toString.call(error)
  const frames =
    stack === header || stack.startsWith(`${header}\n`)
      ? stack.slice(header.length + 1)
      : stack
  named.stack = frames ? `${named}\n${frames}` : named.toString()
  reportError(named)
}
