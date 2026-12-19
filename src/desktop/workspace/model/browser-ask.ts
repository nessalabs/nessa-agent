export type BrowserTool =
  | "browser_tabs"
  | "browser_read"
  | "browser_screenshot"
  | "browser_navigate"
  | "browser_act"

export type BrowserStepKind =
  "click" | "type" | "press" | "scroll" | "select" | "waitForLoad"

export interface BrowserStep {
  readonly kind: BrowserStepKind
  readonly element?: number
  readonly text?: string
  readonly omitted?: number
  readonly key?: string
  readonly deltaY?: number
}

/**
 * What a browser review asks, as the gateway checks it. `site` is the one a
 * remembered allow would keep; `sites` the tab list's; `tab`, `document` and
 * `request` the page and the effect an act is about.
 */
export interface BrowserAsk {
  readonly tool: BrowserTool
  readonly site?: string
  readonly sites: readonly string[]
  readonly tab?: string
  readonly document?: string
  readonly request?: string
  readonly url?: string
  readonly steps: readonly BrowserStep[]
  /** The tabs the agent would be shown, as the gateway's own listing gave them. */
  readonly tabs: readonly BrowserCardTab[]
}

/** One tab a card shows: its cleaned title and its site. */
export interface BrowserCardTab {
  readonly title: string
  readonly site: string
}

/** The host of an address, or `null` for text that is not one. */
export function hostOf(url: string): string | null {
  return URL.canParse(url) ? new URL(url).hostname : null
}

/** What the page said element N is, for the person. */
export interface BrowserElement {
  readonly element: number
  readonly role: string
  readonly name: string
  readonly labelled?: string
  readonly hidden: boolean
}

export type BrowserSaid = readonly (string | { readonly name: string })[]

const named = (name: string) => ({ name })

/** How a card answered, as the browser tool's result records it. */
export type BrowserAnswered = "allowed_once" | "allowed_always" | "denied" | "ended"

/** The element numbers an act's steps name, once each, in order. */
export function namedElements(ask: BrowserAsk): readonly number[] {
  const seen: number[] = []
  for (const step of ask.steps) {
    if (step.element !== undefined && !seen.includes(step.element))
      seen.push(step.element)
  }
  return seen
}

/** What element `n` is called on the card: the page's name, or its number. */
export function elementName(
  n: number,
  elements: ReadonlyMap<number, BrowserElement> | undefined,
): string {
  const name = elements?.get(n)?.name.trim()
  return name ? name : `element ${n}`
}

const weight: Readonly<Record<BrowserStepKind, number>> = {
  click: 3,
  press: 3,
  select: 2,
  type: 2,
  scroll: 1,
  waitForLoad: 0,
}

/**
 * What an act does, in a few words, naming its most serious step: a click
 * or key press is never hidden behind "fill in a form".
 */
export function actPhrase(
  ask: BrowserAsk,
  elements: ReadonlyMap<number, BrowserElement> | undefined,
): BrowserSaid {
  const clicks = ask.steps.filter((step) => step.kind === "click")
  const presses = ask.steps.filter((step) => step.kind === "press")
  const fills = ask.steps.filter((step) => step.kind === "type" || step.kind === "select")
  const top = Math.max(0, ...ask.steps.map((step) => weight[step.kind]))
  if (top === 3) {
    const lead: BrowserSaid = fills.length > 0 ? ["fill in a form and "] : []
    const [click] = clicks
    const [press] = presses
    if (click && clicks.length === 1 && presses.length === 0)
      return [...lead, "click ", named(elementName(click.element ?? 0, elements))]
    if (press && presses.length === 1 && clicks.length === 0)
      return [...lead, "press ", named(press.key ?? "a key")]
    return [...lead, `take ${ask.steps.length} steps`]
  }
  if (top === 2) return ["fill in a form"]
  if (top === 1) return ["scroll"]
  return ["wait for the page"]
}

/** The card's head: the agent, then what it wants, then where. */
export function browserHead(
  ask: BrowserAsk,
  agent: string,
  elements?: ReadonlyMap<number, BrowserElement>,
): BrowserSaid {
  const who = named(agent)
  const site = ask.site ? [named(ask.site)] : []
  switch (ask.tool) {
    case "browser_tabs":
      return [who, " wants to see your open tabs"]
    case "browser_read":
      return [who, " wants to read ", ...(site.length ? site : ["a tab"])]
    case "browser_screenshot":
      return [who, " wants to see ", ...(site.length ? site : ["a tab"])]
    case "browser_navigate":
      return [who, " wants to open ", ...(site.length ? site : ["a page"])]
    case "browser_act":
      return [
        who,
        " wants to ",
        ...actPhrase(ask, elements),
        ...(site.length ? [" on ", ...site] : []),
      ]
  }
}

/** One step of an act as a row: its verb and what it touches. */
export function stepRow(
  step: BrowserStep,
  elements: ReadonlyMap<number, BrowserElement> | undefined,
): {
  readonly verb: string
  readonly value?: string
  readonly more?: number
  readonly said: BrowserSaid
} {
  const target = step.element === undefined ? "" : elementName(step.element, elements)
  switch (step.kind) {
    case "click":
      return { verb: "Click", said: [named(target)] }
    case "type":
      return {
        verb: "Type",
        value: step.text ?? "",
        ...(step.omitted ? { more: step.omitted } : {}),
        said: ["into ", named(target)],
      }
    case "select":
      return {
        verb: "Choose",
        value: step.text ?? "",
        ...(step.omitted ? { more: step.omitted } : {}),
        said: ["in ", named(target)],
      }
    case "press":
      return { verb: "Press", said: [named(step.key ?? "")] }
    case "scroll":
      return { verb: "Scroll", said: [(step.deltaY ?? 0) < 0 ? "up" : "down"] }
    case "waitForLoad":
      return { verb: "Wait", said: ["for the page to load"] }
  }
}

/** What the tool does, for the line a card folds into. */
function toolPhrase(tool: BrowserTool): string {
  switch (tool) {
    case "browser_tabs":
      return "see your open tabs"
    case "browser_read":
      return "read"
    case "browser_screenshot":
      return "see"
    case "browser_navigate":
      return "open"
    case "browser_act":
      return "use"
  }
}

/**
 * The line a card folds into once the browser tool's result says how it was
 * answered. Only that result decides it: an answer given anywhere, on the
 * phone or in the bar on the tab, folds every card the same way.
 */
export function foldedLine(
  tool: BrowserTool,
  answered: BrowserAnswered,
  agent: string,
  site?: string,
): BrowserSaid {
  const phrase = toolPhrase(tool)
  const where = tool !== "browser_tabs" && site ? [" ", named(site)] : []
  switch (answered) {
    case "allowed_once":
      return ["You allowed ", named(agent), ` to ${phrase}`, ...where, " once"]
    case "allowed_always":
      return ["You allowed ", named(agent), ` to ${phrase}`, ...where, " from now on"]
    case "denied":
      return ["You didn’t let ", named(agent), ` ${phrase}`, ...where]
    case "ended":
      return [named(agent), `’s ask to ${phrase}`, ...where, " ended unanswered"]
  }
}

/**
 * The answer a browser tool's result records, if it records one. The gateway
 * writes `asked` on every result whose ask was shown, refusals included.
 */
export function answeredOf(result: unknown): BrowserAnswered | undefined {
  if (typeof result !== "object" || result === null) return undefined
  const record = result as Record<string, unknown>
  const asked = Object.hasOwn(record, "asked") ? record["asked"] : undefined
  return asked === "allowed_once" ||
    asked === "allowed_always" ||
    asked === "denied" ||
    asked === "ended"
    ? asked
    : undefined
}

const tools: readonly BrowserTool[] = [
  "browser_tabs",
  "browser_read",
  "browser_screenshot",
  "browser_navigate",
  "browser_act",
]

/** Whether `name` is one of Nessa's browser tools. */
export function isBrowserTool(name: string): name is BrowserTool {
  return (tools as readonly string[]).includes(name)
}
