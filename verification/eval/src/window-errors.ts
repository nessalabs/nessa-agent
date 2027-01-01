import type { Page, Request } from "playwright"

const CUT_IMPORT = "TypeError: Importing a module script failed."
const CUT_IMPORTS: readonly string[] = [
  CUT_IMPORT,
  `[nessa] the host did not keep the window failure ${CUT_IMPORT}`,
]

function isFaviconUrl(url: string): boolean {
  try {
    return new URL(url).pathname === "/favicon.ico"
  } catch {
    return false
  }
}

export function windowErrors(
  page: Pick<Page, "on" | "mainFrame">,
): () => readonly string[] {
  let errors: string[] = []
  let leavingFrom: number | null = null
  const add = (text: string) => errors.push(text)
  const leavesPage = (request: Request) =>
    request.isNavigationRequest() && request.frame() === page.mainFrame()
  page.on("request", (request) => {
    if (leavesPage(request)) leavingFrom ??= errors.length
  })
  page.on("requestfailed", (request) => {
    if (leavesPage(request)) leavingFrom = null
  })
  page.on("framenavigated", (frame) => {
    if (frame !== page.mainFrame() || leavingFrom === null) return
    const from = leavingFrom
    errors = errors.filter((text, at) => at < from || !CUT_IMPORTS.includes(text))
    leavingFrom = null
  })
  page.on("pageerror", (error) => add(error.message))
  page.on("console", (message) => {
    if (message.type() !== "error") return
    const url = message.location().url
    if (url && isFaviconUrl(url)) return
    add(
      url && message.text().startsWith("Failed to load resource:")
        ? `${message.text()} (${url})`
        : message.text(),
    )
  })
  return () => [...errors]
}
