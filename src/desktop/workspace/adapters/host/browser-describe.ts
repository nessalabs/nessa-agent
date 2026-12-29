import {
  namedElements,
  type BrowserAsk,
  type BrowserElement,
} from "../../../../conversation"
import { createContext, useContext, useEffect, useState } from "react"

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

const KEPT_ASKS = 32

export type BrowserDescribeQuery = {
  tab: string
  document: string
  request: string
  elements: number[]
}

export type BrowserDescriber = (
  review: string,
  query: BrowserDescribeQuery,
) => Promise<ReadonlyMap<number, BrowserElement> | null>

export function createBrowserDescriber(): BrowserDescriber {
  const asked = new Map<string, Promise<ReadonlyMap<number, BrowserElement> | null>>()

  return function describeOnce(
    review: string,
    query: BrowserDescribeQuery,
  ): Promise<ReadonlyMap<number, BrowserElement> | null> {
    const held = asked.get(review)
    if (held) return held
    const made = import("../../../../host/window")
      .then(({ browserDescribe }) => browserDescribe(query))
      .then(describedElements, () => null)
      .then((elements) => {
        if (elements === null && asked.get(review) === made) asked.delete(review)
        return elements
      })
    asked.set(review, made)
    const oldest = asked.keys().next().value
    if (asked.size > KEPT_ASKS && oldest !== undefined) asked.delete(oldest)
    return made
  }
}

export const BrowserDescriberContext = createContext<BrowserDescriber>(
  createBrowserDescriber(),
)

export function useDescribedElements(
  review: string,
  ask: BrowserAsk | undefined,
): ReadonlyMap<number, BrowserElement> | undefined {
  const describeOnce = useContext(BrowserDescriberContext)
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
    void describeOnce(review, {
      tab,
      document,
      request,
      elements: wanted.split(",").map(Number),
    }).then((elements) => {
      if (live && elements) setDescribed({ review, elements })
    })
    return () => {
      live = false
    }
  }, [describeOnce, review, tab, document, request, wanted])
  return described?.review === review ? described.elements : undefined
}
