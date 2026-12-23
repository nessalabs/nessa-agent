export type Trust = "nessa" | "team" | "local" | "blocked"

export type GatewayAsk =
  | "chats.read"
  | "chats.change"
  | "chats.read.everywhere"
  | "chats.change.everywhere"
  | "issues.read"
  | "issues.change"
  | "issues.read.everywhere"
  | "issues.change.everywhere"
  | "artifacts.change"
  | "records.read"
  | "records.change"
  | "workspace.change"

export type ComputerAsk = "localCode" | "notifications" | "tray"

export type AskName = GatewayAsk | ComputerAsk

export interface AskFacts {
  readonly label: string
  readonly group: string
  readonly critical: boolean
  readonly detail?: string
  readonly startsOff?: boolean
}

const everywhere = (label: string, detail?: string): AskFacts => ({
  label,
  group: "Critical",
  critical: true,
  startsOff: true,
  detail,
})

const GATEWAY_ASKS: Readonly<Record<GatewayAsk, AskFacts>> = {
  "chats.read": { label: "Read its own chats", group: "Its chats", critical: false },
  "chats.change": {
    label: "Read, start and message its own chats",
    group: "Its chats",
    critical: false,
  },
  "issues.read": {
    label: "Read its project’s issues",
    group: "Its project",
    critical: false,
  },
  "issues.change": {
    label: "Read its project’s issues and open new ones",
    group: "Its project",
    critical: false,
  },
  "artifacts.change": {
    label: "Save artifacts under its name",
    group: "Its project",
    critical: false,
  },
  "records.read": {
    label: "Read the data it keeps",
    group: "Its project",
    critical: false,
  },
  "records.change": {
    label: "Keep data for itself and its agents",
    group: "Its project",
    critical: false,
  },
  "workspace.change": {
    label: "Open chats in Nessa’s window",
    group: "Nessa’s window",
    critical: false,
  },
  "chats.read.everywhere": everywhere("Read all your chats"),
  "chats.change.everywhere": everywhere(
    "Use all your chats",
    "It can read, start, message and stop any chat, even one whose agent has full access to this computer",
  ),
  "issues.read.everywhere": everywhere("Read issues in all your projects"),
  "issues.change.everywhere": everywhere(
    "Read issues in all your projects and open new ones",
  ),
}

const COMPUTER_ASKS: Readonly<Record<ComputerAsk, AskFacts>> = {
  notifications: {
    label: "Show notifications",
    group: "This computer",
    critical: false,
  },
  tray: {
    label: "Keep an item in the menu bar",
    group: "This computer",
    critical: false,
  },
  localCode: {
    label: "Run programs on this computer",
    group: "Critical",
    critical: true,
  },
}

function gatewayAsk(name: string): name is GatewayAsk {
  return Object.hasOwn(GATEWAY_ASKS, name)
}

function computerAsk(name: string): name is ComputerAsk {
  return Object.hasOwn(COMPUTER_ASKS, name)
}

export const FOLD_AFTER = 5

export const CRITICAL_WORDS = "Only if you trust where it came from"

const UNKNOWN_WORDS = "This version of Nessa doesn’t know it"

export function askFacts(name: AskName): AskFacts {
  return gatewayAsk(name) ? GATEWAY_ASKS[name] : COMPUTER_ASKS[name]
}

function startsOff(name: AskName): boolean {
  return askFacts(name).startsOff === true
}

export const GIVEN: Readonly<Record<GatewayAsk, readonly GatewayAsk[]>> = {
  "chats.read": ["chats.read"],
  "chats.change": ["chats.read", "chats.change"],
  "chats.read.everywhere": ["chats.read", "chats.read.everywhere"],
  "chats.change.everywhere": [
    "chats.read",
    "chats.change",
    "chats.read.everywhere",
    "chats.change.everywhere",
  ],
  "issues.read": ["issues.read"],
  "issues.change": ["issues.read", "issues.change"],
  "issues.read.everywhere": ["issues.read", "issues.read.everywhere"],
  "issues.change.everywhere": [
    "issues.read",
    "issues.change",
    "issues.read.everywhere",
    "issues.change.everywhere",
  ],
  "artifacts.change": ["artifacts.change"],
  "records.read": ["records.read"],
  "records.change": ["records.read", "records.change"],
  "workspace.change": ["workspace.change"],
}

function given(name: AskName): readonly AskName[] {
  return gatewayAsk(name) ? GIVEN[name] : [name]
}

export function offWith<Name extends AskName>(
  asks: readonly Name[],
  off: readonly AskName[],
): Name[] {
  return asks.filter((ask) => given(ask).some((name) => off.includes(name)))
}

export function offAfter<Name extends AskName>(
  asks: readonly Name[],
  off: readonly Name[],
  name: Name,
  on: boolean,
): Name[] {
  return offWith(
    asks,
    on ? off.filter((each) => !given(name).includes(each)) : [...off, name],
  )
}

export function groupWords(lines: readonly AskLine[]): string {
  return lines
    .filter(
      ({ name }) =>
        !lines.some((other) => other.name !== name && given(other.name).includes(name)),
    )
    .map(({ facts: { label } }, at) =>
      at === 0 ? label : label.charAt(0).toLowerCase() + label.slice(1),
    )
    .join(", ")
}

export interface NamedAsk {
  readonly label: string
  readonly caution?: string
}

export function namedAsk(name: string): NamedAsk {
  if (!gatewayAsk(name) && !computerAsk(name))
    return { label: name, caution: UNKNOWN_WORDS }
  const { label, critical, detail } = askFacts(name)
  return critical ? { label, caution: detail ?? CRITICAL_WORDS } : { label }
}

export interface AskLine<Name extends AskName = AskName> {
  readonly name: Name
  readonly facts: AskFacts
}

export function asksByWeight<Name extends AskName>(asks: readonly Name[]) {
  const lines: AskLine<Name>[] = asks.map((name) => ({ name, facts: askFacts(name) }))
  return {
    critical: lines.filter((line) => line.facts.critical),
    normal: lines.filter((line) => !line.facts.critical),
  }
}

export interface SheetLayout {
  readonly critical: readonly AskLine[]
  readonly normal:
    | { readonly kind: "flat"; readonly lines: readonly AskLine[] }
    | {
        readonly kind: "groups"
        readonly groups: readonly {
          readonly name: string
          readonly lines: readonly AskLine[]
        }[]
      }
}

export function sheetLayout(asks: readonly AskName[]): SheetLayout {
  const { critical, normal } = asksByWeight(asks)
  if (normal.length <= FOLD_AFTER)
    return { critical, normal: { kind: "flat", lines: normal } }
  const groups: { name: string; lines: AskLine[] }[] = []
  for (const line of normal) {
    const group = groups.find((each) => each.name === line.facts.group)
    if (group) group.lines.push(line)
    else groups.push({ name: line.facts.group, lines: [line] })
  }
  return { critical, normal: { kind: "groups", groups } }
}

export type SheetPurpose = "setup" | "update"

export type SheetState =
  | { readonly kind: "closed"; readonly seq: number }
  | {
      readonly kind: "open"
      readonly seq: number
      readonly purpose: SheetPurpose
      readonly appId: string
      readonly digest: string
      readonly asks: readonly AskName[]
      readonly unknown: readonly string[]
      readonly off: readonly AskName[]
      readonly place: "sidebar" | undefined
      readonly placeOn: boolean
      readonly trust: Trust
    }

export type SheetEvent =
  | {
      readonly type: "open"
      readonly seq: number
      readonly appId: string
      readonly digest: string
      readonly capabilities: readonly string[]
      readonly desktop: readonly string[]
      readonly place: "sidebar" | undefined
      readonly trust: Trust
    }
  | {
      readonly type: "openUpdate"
      readonly seq: number
      readonly appId: string
      readonly digest: string
      readonly capabilities: readonly string[]
      readonly desktop: readonly string[]
      readonly off: readonly string[]
      readonly trust: Trust
    }
  | { readonly type: "turn"; readonly name: AskName; readonly on: boolean }
  | {
      readonly type: "turnGroup"
      readonly names: readonly AskName[]
      readonly on: boolean
    }
  | { readonly type: "turnPlace"; readonly on: boolean }
  | { readonly type: "setUp" }
  | { readonly type: "cancel" }

export const closedSheet: SheetState = { kind: "closed", seq: 0 }

export interface SetupAnswer {
  readonly seq: number
  readonly appId: string
  readonly computer: readonly ComputerAsk[]
  readonly turnedOff: readonly GatewayAsk[]
  readonly pin: boolean
}

export function setupAnswer(state: SheetState): SetupAnswer | undefined {
  if (state.kind !== "open" || !canSetUp(state)) return undefined
  const on = (name: AskName) => !state.off.includes(name)
  return {
    seq: state.seq,
    appId: state.appId,
    computer: state.asks.filter(computerAsk).filter(on),
    turnedOff: state.asks.filter(gatewayAsk).filter((name) => !on(name)),
    pin: state.place === "sidebar" && state.placeOn,
  }
}

export function canSetUp(state: Extract<SheetState, { kind: "open" }>): boolean {
  return state.trust !== "blocked" && state.unknown.length === 0
}

function unique<T>(names: readonly T[]): T[] {
  return [...new Set(names)]
}

export function sheetReducer(state: SheetState, event: SheetEvent): SheetState {
  switch (event.type) {
    case "open": {
      if (event.seq <= state.seq) return state
      const asks: AskName[] = [
        ...unique(event.capabilities.filter(gatewayAsk)),
        ...unique(event.desktop.filter(computerAsk)),
      ]
      const unknown = unique([
        ...event.capabilities.filter((name) => !gatewayAsk(name)),
        ...event.desktop.filter((name) => !computerAsk(name)),
      ])
      return {
        kind: "open",
        seq: event.seq,
        purpose: "setup",
        appId: event.appId,
        digest: event.digest,
        asks,
        unknown,
        off: offWith(asks, asks.filter(startsOff)),
        place: event.place,
        placeOn: event.place !== undefined,
        trust: event.trust,
      }
    }
    case "openUpdate": {
      const opened = sheetReducer(state, { ...event, type: "open", place: undefined })
      if (opened.kind !== "open") return opened
      return {
        ...opened,
        purpose: "update",
        off: offWith(
          opened.asks,
          opened.asks.filter((name) => event.off.includes(name)),
        ),
      }
    }
    case "turn": {
      if (state.kind !== "open" || !state.asks.includes(event.name)) return state
      return { ...state, off: offAfter(state.asks, state.off, event.name, event.on) }
    }
    case "turnGroup":
      return event.names.reduce(
        (next, name) => sheetReducer(next, { type: "turn", name, on: event.on }),
        state,
      )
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

export function trustWords(trust: Trust): string {
  return TRUST_WORDS[trust]
}

export function offBeforeUpdate(
  gateway: {
    readonly turnedOff: readonly GatewayAsk[]
    readonly added: readonly GatewayAsk[]
  },
  computer: {
    readonly requested: readonly string[]
    readonly granted: readonly string[]
  },
): readonly AskName[] {
  return [
    ...gateway.turnedOff,
    ...gateway.added.filter(startsOff),
    ...computer.requested
      .filter(computerAsk)
      .filter((name) => !computer.granted.includes(name)),
  ]
}

export type SetupStepName = "row" | "project" | "live"

export function setupIsLive(
  setup: { readonly step: SetupStepName } | undefined,
): boolean {
  return setup === undefined || setup.step === "live"
}
