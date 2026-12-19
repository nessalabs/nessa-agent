import { useEffect, useState } from "react"
import {
  namedElements,
  type BrowserAsk,
  type BrowserElement,
} from "../../model/browser-ask"

/** Read what the host answered for a describe, keeping only what it may say. */
export function describedElements(
  value: unknown,
): ReadonlyMap<number, BrowserElement> | null {
  if (typeof value !== "object" || value === null) return null
  const answer = value as Record<string, unknown>
  if (answer["kind"] !== "elements" || !Array.isArray(answer["elements"])) return null
  const found = new Map<number, BrowserElement>()
  for (const item of answer["elements"] as unknown[]) {
    if (typeof item !== "object" || item === null) continue
    const row = item as Record<string, unknown>
    const element = row["element"]
    const name = row["name"]
    if (typeof element !== "number" || typeof name !== "string") continue
    const labelled = row["labelled"]
    found.set(element, {
      element,
      role: typeof row["role"] === "string" ? row["role"] : "",
      name: name.slice(0, 200),
      ...(typeof labelled === "string" && labelled
        ? { labelled: labelled.slice(0, 200) }
        : {}),
      hidden: row["hidden"] !== false,
    })
  }
  return found
}

/**
 * What the page calls the elements an act names, asked of the host once per
 * review. A late answer for a review no longer shown is dropped.
 */
export function useDescribedElements(
  review: string,
  ask: BrowserAsk | undefined,
): ReadonlyMap<number, BrowserElement> | undefined {
  const [described, setDescribed] = useState<{
    review: string
    elements: ReadonlyMap<number, BrowserElement>
  } | null>(null)
  const tab = ask?.tab
  const document = ask?.document
  const request = ask?.request
  const wanted = ask ? namedElements(ask).join(",") : ""
  useEffect(() => {
    if (!tab || !document || !request || wanted === "") return
    let live = true
    void import("../../../../host/window")
      .then(({ browserDescribe }) =>
        browserDescribe({
          tab,
          document,
          request,
          elements: wanted.split(",").map(Number),
        }),
      )
      .then((value) => {
        const elements = describedElements(value)
        if (live && elements) setDescribed({ review, elements })
      })
    return () => {
      live = false
    }
  }, [review, tab, document, request, wanted])
  return described?.review === review ? described.elements : undefined
}
