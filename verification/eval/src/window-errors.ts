import type { Page } from "playwright"

const CUT_IMPORT = /Importing a module script failed| did not load Error: /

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
  const errors: string[] = []
  let leaving = false
  const add = (text: string) => {
    if (leaving && CUT_IMPORT.test(text)) return
    errors.push(text)
  }
  page.on("request", (request) => {
    if (request.isNavigationRequest() && request.frame() === page.mainFrame())
      leaving = true
  })
  page.on("requestfailed", (request) => {
    if (request.isNavigationRequest() && request.frame() === page.mainFrame())
      leaving = false
  })
  page.on("framenavigated", (frame) => {
    if (frame === page.mainFrame()) leaving = false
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
