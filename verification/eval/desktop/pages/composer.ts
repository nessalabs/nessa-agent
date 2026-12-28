import type { Locator } from "playwright"

export function messageText(field: Locator): Promise<string> {
  return field.evaluate((element) => {
    if (element instanceof HTMLTextAreaElement) return element.value
    const words = (node: Node): string => {
      if (node instanceof HTMLElement && node.dataset.chipId)
        return node.querySelector<HTMLElement>("[title]")?.title ?? ""
      if (!node.hasChildNodes()) return node.textContent ?? ""
      return Array.from(node.childNodes).map(words).join("")
    }
    return Array.from(element.children)
      .map((line) => words(line).replaceAll("\u200b", ""))
      .join("\n")
  })
}

export function messageHint(field: Locator): Promise<string | null> {
  return field.evaluate(
    (element) =>
      element.getAttribute("placeholder") ?? element.getAttribute("aria-placeholder"),
  )
}
