/**
 * The setup sheet (PLUGIN-003/004/005/007): the one ask an app makes. It
 * lists what the app asks for, normal ones as lines folded into groups past
 * five, critical ones as their own cards never folded, its trust tag and the
 * place it asks for, and answers what the person left on.
 *
 * ```text
 * closed ──open{app, asks, place, trust}──▶ open (seq + 1, everything on)
 * open ──turn{name, on}──▶ open      only a name the app asks for
 * open ──turnPlace{on}──▶ open       only when the app asks for a place
 * open ──setUp──▶ closed + answer    never for a blocked app
 * open ──cancel──▶ closed            no answer
 * ```
 *
 * Bounds: a sheet is O(p) in the asks, p ≤ 14 (every gateway capability and
 * every desktop request); every step is O(p).
 */

/** Who vouches for this version of the app. */
export type Trust = "nessa" | "team" | "local" | "blocked"

/** Which owner keeps the person's answer for one ask. */
export type AskOwner = "gateway" | "computer"

export interface AskFacts {
  readonly label: string
  readonly group: string
  readonly critical: boolean
  readonly owner: AskOwner
}

const ASKS: Readonly<Record<string, AskFacts>> = {
  list: { label: "See its own chats", group: "Its chats", critical: false, owner: "gateway" },
  read: { label: "Read its own chats", group: "Its chats", critical: false, owner: "gateway" },
  create: { label: "Start chats", group: "Its chats", critical: false, owner: "gateway" },
  subscribe: { label: "Follow its chats live", group: "Its chats", critical: false, owner: "gateway" },
  stop: { label: "Stop its chats", group: "Its chats", critical: false, owner: "gateway" },
  send: { label: "Send messages in its chats", group: "Its chats", critical: false, owner: "gateway" },
  tabs: { label: "Open tabs in its project", group: "Its project", critical: false, owner: "gateway" },
  issues: { label: "Open issues an agent picks up", group: "Its project", critical: false, owner: "gateway" },
  artifacts: { label: "Save artifacts under its name", group: "Its project", critical: false, owner: "gateway" },
  notifications: { label: "Show notifications", group: "This computer", critical: false, owner: "computer" },
  tray: { label: "Keep an item in the menu bar", group: "This computer", critical: false, owner: "computer" },
  readOthers: { label: "Read your other projects and chats", group: "Critical", critical: true, owner: "gateway" },
  github: { label: "Use your GitHub sign-in", group: "Critical", critical: true, owner: "gateway" },
  localCode: { label: "Run programs on this computer", group: "Critical", critical: true, owner: "computer" },
}

/** Past this many normal asks, the sheet folds them into groups. */
export const FOLD_AFTER = 5

/** What the sheet knows of one ask, or undefined for a name it does not know. */
export function askFacts(name: string): AskFacts | undefined {
  return Object.hasOwn(ASKS, name) ? ASKS[name] : undefined
}

export interface AskLine {
  readonly name: string
  readonly facts: AskFacts
}

export interface SheetLayout {
  readonly critical: readonly AskLine[]
  readonly normal:
    | { readonly kind: "flat"; readonly lines: readonly AskLine[] }
    | {
        readonly kind: "groups"
        readonly groups: readonly { readonly name: string; readonly lines: readonly AskLine[] }[]
      }
}

/** How the sheet lays out `asks`: critical cards first, never folded. */
export function sheetLayout(asks: readonly string[]): SheetLayout {
  const lines: AskLine[] = []
  for (const name of asks) {
    const facts = askFacts(name)
    if (facts) lines.push({ name, facts })
  }
  const critical = lines.filter((line) => line.facts.critical)
  const normal = lines.filter((line) => !line.facts.critical)
  if (normal.length <= FOLD_AFTER) return { critical, normal: { kind: "flat", lines: normal } }
  const groups: { name: string; lines: AskLine[] }[] = []
  for (const line of normal) {
    const group = groups.find((each) => each.name === line.facts.group)
    if (group) group.lines.push(line)
    else groups.push({ name: line.facts.group, lines: [line] })
  }
  return { critical, normal: { kind: "groups", groups } }
}

export type SheetState =
  | { readonly kind: "closed"; readonly seq: number }
  | {
      readonly kind: "open"
      readonly seq: number
      readonly appId: string
      readonly digest: string
      readonly asks: readonly string[]
      readonly off: readonly string[]
      readonly place: "sidebar" | undefined
      readonly placeOn: boolean
      readonly trust: Trust
    }

export type SheetEvent =
  | {
      readonly type: "open"
      readonly appId: string
      readonly digest: string
      readonly asks: readonly string[]
      readonly place: "sidebar" | undefined
      readonly trust: Trust
    }
  | { readonly type: "turn"; readonly name: string; readonly on: boolean }
  | { readonly type: "turnPlace"; readonly on: boolean }
  | { readonly type: "setUp" }
  | { readonly type: "cancel" }

export const closedSheet: SheetState = { kind: "closed", seq: 0 }

/** What the person left on, split by the owner that keeps each answer. */
export interface SetupAnswer {
  readonly seq: number
  readonly appId: string
  /** Desktop asks left on, for the computer to grant. */
  readonly computer: readonly string[]
  /** Gateway asks turned off, for the gateway to keep off. */
  readonly turnedOff: readonly string[]
  readonly pin: boolean
}

/** The answer `setUp` gives from `state`, or undefined when none may be given. */
export function setupAnswer(state: SheetState): SetupAnswer | undefined {
  if (state.kind !== "open" || state.trust === "blocked") return undefined
  const on = (name: string) => !state.off.includes(name)
  const owned = (name: string, owner: AskOwner) => askFacts(name)?.owner === owner
  return {
    seq: state.seq,
    appId: state.appId,
    computer: state.asks.filter((name) => owned(name, "computer") && on(name)),
    turnedOff: state.asks.filter((name) => owned(name, "gateway") && !on(name)),
    pin: state.place === "sidebar" && state.placeOn,
  }
}

export function sheetReducer(state: SheetState, event: SheetEvent): SheetState {
  switch (event.type) {
    case "open": {
      const asks = [...new Set(event.asks.filter((name) => askFacts(name) !== undefined))]
      return {
        kind: "open",
        seq: state.seq + 1,
        appId: event.appId,
        digest: event.digest,
        asks,
        off: [],
        place: event.place,
        placeOn: event.place !== undefined,
        trust: event.trust,
      }
    }
    case "turn": {
      if (state.kind !== "open" || !state.asks.includes(event.name)) return state
      const off = state.off.filter((name) => name !== event.name)
      return { ...state, off: event.on ? off : [...off, event.name] }
    }
    case "turnPlace":
      if (state.kind !== "open" || state.place === undefined) return state
      return { ...state, placeOn: event.on }
    case "setUp":
      if (setupAnswer(state) === undefined) return state
      return { kind: "closed", seq: state.seq }
    case "cancel":
      return state.kind === "open" ? { kind: "closed", seq: state.seq } : state
  }
}

const TRUST_WORDS: Readonly<Record<Trust, string>> = {
  nessa: "Made by Nessa",
  team: "Approved by your team",
  local: "Local app · not checked by Nessa",
  blocked: "Blocked by your team",
}

/** The sheet's trust tag, in words. */
export function trustWords(trust: Trust): string {
  return TRUST_WORDS[trust]
}
