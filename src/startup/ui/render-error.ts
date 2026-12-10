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
