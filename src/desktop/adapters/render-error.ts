import { componentsOf } from "../../startup/ui/render-error"

export function reportWithComponents(error: unknown, info: { componentStack?: string }) {
  const where = componentsOf(info)
  if (!where || !(error instanceof Error)) return reportError(error)
  const message = error.message.split("\n")[0]
  const named = new Error(`${message} (in ${where})`, { cause: error })
  named.name = error.name
  const stack = error.stack ?? ""
  const header = Error.prototype.toString.call(error)
  const frames =
    stack === header || stack.startsWith(`${header}\n`)
      ? stack.slice(header.length + 1)
      : stack
  named.stack = frames ? `${named}\n${frames}` : named.toString()
  reportError(named)
}
