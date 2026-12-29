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

export interface BrowserAsk {
  readonly tool: BrowserTool
  readonly site?: string
  readonly sites: readonly string[]
  readonly tab?: string
  readonly document?: string
  readonly request?: string
  readonly url?: string
  readonly steps: readonly BrowserStep[]
  readonly tabs: readonly BrowserCardTab[]
  readonly tabsOmitted?: number
}

export interface BrowserCardTab {
  readonly title: string
  readonly site: string
}

export function hostOf(url: string): string | null {
  return URL.canParse(url) ? new URL(url).hostname : null
}

export interface BrowserElement {
  readonly element: number
  readonly role: string
  readonly name: string
  readonly labelled?: string
  readonly hidden: boolean
}

export type BrowserSaid = readonly (
  string | { readonly name: string; readonly target?: true }
)[]

const named = (name: string) => ({ name })
const target = (name: string) => ({ name, target: true as const })

export type BrowserAnswered = "allowed_once" | "allowed_always" | "denied" | "ended"

export function namedElements(ask: BrowserAsk): readonly number[] {
  const seen: number[] = []
  for (const step of ask.steps) {
    if (step.element !== undefined && !seen.includes(step.element))
      seen.push(step.element)
  }
  return seen
}

const unnamed = "something without a name"

export function elementName(
  n: number,
  elements: ReadonlyMap<number, BrowserElement> | undefined,
): string {
  const name = elements?.get(n)?.name.trim()
  return name ? name : unnamed
}

const weight: Readonly<Record<BrowserStepKind, number>> = {
  click: 3,
  press: 3,
  select: 2,
  type: 2,
  scroll: 1,
  waitForLoad: 0,
}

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
      return [...lead, "click ", target(elementName(click.element ?? 0, elements))]
    if (press && presses.length === 1 && clicks.length === 0)
      return [...lead, "press ", target(press.key ?? "a key")]
    return [...lead, `take ${ask.steps.length} steps`]
  }
  if (top === 2) return ["fill in a form"]
  if (top === 1) return ["scroll"]
  return ["wait for the page"]
}

function fillsForm(ask: BrowserAsk): boolean {
  return ask.steps.some((step) => step.kind === "type" || step.kind === "select")
}

export function browserHead(
  ask: BrowserAsk,
  agent: string,
  elements?: ReadonlyMap<number, BrowserElement>,
  steps: "listed-below" | "not-listed" = "not-listed",
): BrowserSaid {
  const who = named(agent)
  const site = ask.site ? [named(ask.site)] : []
  const aimed = ask.site ? [target(ask.site)] : []
  switch (ask.tool) {
    case "browser_tabs":
      return [who, " wants to see your open tabs"]
    case "browser_read":
      return [who, " wants to read ", ...(aimed.length ? aimed : ["a tab"])]
    case "browser_screenshot":
      return [who, " wants to see ", ...(aimed.length ? aimed : ["a tab"])]
    case "browser_navigate":
      return [who, " wants to open ", ...(aimed.length ? aimed : ["a page"])]
    case "browser_act":
      return [
        who,
        " wants to ",
        ...(steps === "listed-below" && fillsForm(ask)
          ? ["fill in a form"]
          : actPhrase(ask, elements)),
        ...(site.length ? [" on ", ...site] : []),
      ]
  }
}

export interface StepRow {
  readonly lead: BrowserSaid
  readonly value?: string
  readonly more?: number
  readonly said: BrowserSaid
}

function deed(
  verb: string,
  said: BrowserSaid,
  isFirst: boolean,
): Pick<StepRow, "lead" | "said"> {
  return isFirst
    ? { lead: [verb], said }
    : { lead: ["Then"], said: [`${verb} `, ...said] }
}

export function stepRow(
  step: BrowserStep,
  elements: ReadonlyMap<number, BrowserElement> | undefined,
  isFirst: boolean,
): StepRow {
  switch (step.kind) {
    case "type":
    case "select": {
      const field = elements?.get(step.element ?? 0)?.name.trim()
      return {
        lead: [field ? named(field) : "A field"],
        value: step.text ?? "",
        ...(step.omitted ? { more: step.omitted } : {}),
        said: [],
      }
    }
    case "click":
      return deed("Click", [named(elementName(step.element ?? 0, elements))], isFirst)
    case "press":
      return deed("Press", [named(step.key ?? "")], isFirst)
    case "scroll":
      return deed("Scroll", [(step.deltaY ?? 0) < 0 ? "up" : "down"], isFirst)
    case "waitForLoad":
      return deed("Wait", ["for the page to load"], isFirst)
  }
}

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

export function foldedLine(
  tool: BrowserTool,
  answered: BrowserAnswered,
  agent: string,
  site?: string,
): BrowserSaid {
  const phrase = toolPhrase(tool)
  const where = tool !== "browser_tabs" && site ? [" ", target(site)] : []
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

export function isBrowserTool(name: string): name is BrowserTool {
  return (tools as readonly string[]).includes(name)
}
