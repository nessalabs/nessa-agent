export type Trust = "nessa" | "team" | "local" | "blocked"

export type GatewayAsk =
  | "sessions.read"
  | "sessions.change"
  | "sessions.read.everywhere"
  | "sessions.change.everywhere"
  | "issues.read"
  | "issues.change"
  | "issues.read.everywhere"
  | "issues.change.everywhere"
  | "artifacts.read"
  | "artifacts.change"
  | "artifacts.read.everywhere"
  | "artifacts.change.everywhere"
  | "records.read"
  | "records.change"
  | "window.change"
  | "window.read.everywhere"
  | "window.change.everywhere"
  | "machines.read.everywhere"
  | "machines.change.everywhere"
  | "terminals.read.everywhere"
  | "terminals.change.everywhere"
  | "sharing.read"
  | "sharing.change"
  | "sharing.read.everywhere"
  | "sharing.change.everywhere"
  | "voice.read.everywhere"
  | "voice.change.everywhere"
  | "usage.read.everywhere"
  | "usage.change.everywhere"
  | "agents.read"
  | "agents.change.everywhere"
  | "projects.read"
  | "projects.change"
  | "projects.read.everywhere"
  | "projects.change.everywhere"
  | "compute.read.everywhere"
  | "compute.change.everywhere"
  | "simulators.read.everywhere"
  | "simulators.change.everywhere"
  | "messages.read.everywhere"
  | "workflows.read.everywhere"
  | "workflows.change.everywhere"
  | "everything"

export type ComputerAsk = "localCode" | "notifications" | "tray"

export type AskName = GatewayAsk | ComputerAsk

const GATEWAY_GROUPS: Readonly<Record<GatewayAsk, string>> = {
  "sessions.read": "Its chats",
  "sessions.change": "Its chats",
  "issues.read": "Its project",
  "issues.change": "Its project",
  "artifacts.read": "Its project",
  "artifacts.change": "Its project",
  "records.read": "Its project",
  "records.change": "Its project",
  "sharing.read": "Its project",
  "sharing.change": "Its project",
  "window.change": "Nessa’s window",
  everything: "Critical",
  "projects.read": "Its project",
  "projects.change": "Its project",
  "projects.read.everywhere": "Critical",
  "projects.change.everywhere": "Critical",
  "agents.read": "Your agents",
  "agents.change.everywhere": "Critical",
  "sessions.read.everywhere": "Critical",
  "sessions.change.everywhere": "Critical",
  "issues.read.everywhere": "Critical",
  "issues.change.everywhere": "Critical",
  "window.read.everywhere": "Critical",
  "window.change.everywhere": "Critical",
  "artifacts.read.everywhere": "Critical",
  "artifacts.change.everywhere": "Critical",
  "machines.read.everywhere": "Critical",
  "machines.change.everywhere": "Critical",
  "terminals.read.everywhere": "Critical",
  "terminals.change.everywhere": "Critical",
  "sharing.read.everywhere": "Critical",
  "sharing.change.everywhere": "Critical",
  "voice.read.everywhere": "Critical",
  "voice.change.everywhere": "Critical",
  "usage.read.everywhere": "Critical",
  "usage.change.everywhere": "Critical",
  "compute.read.everywhere": "Critical",
  "compute.change.everywhere": "Critical",
  "simulators.read.everywhere": "Critical",
  "simulators.change.everywhere": "Critical",
  "messages.read.everywhere": "Critical",
  "workflows.read.everywhere": "Critical",
  "workflows.change.everywhere": "Critical",
}

const COMPUTER_GROUPS: Readonly<Record<ComputerAsk, string>> = {
  notifications: "This computer",
  tray: "This computer",
  localCode: "Critical",
}

export function gatewayAsk(name: string): name is GatewayAsk {
  return Object.hasOwn(GATEWAY_GROUPS, name)
}

export function computerAsk(name: string): name is ComputerAsk {
  return Object.hasOwn(COMPUTER_GROUPS, name)
}

export function askGroup(name: AskName): string {
  return gatewayAsk(name) ? GATEWAY_GROUPS[name] : COMPUTER_GROUPS[name]
}

export function isCritical(name: AskName): boolean {
  return askGroup(name) === "Critical"
}

export function startsOff(name: AskName): boolean {
  return gatewayAsk(name) && isCritical(name)
}

const GIVEN_IN_PART: Readonly<
  Record<Exclude<GatewayAsk, "everything">, readonly GatewayAsk[]>
> = {
  "sessions.read": ["sessions.read"],
  "sessions.change": ["sessions.read", "sessions.change"],
  "sessions.read.everywhere": ["sessions.read", "sessions.read.everywhere"],
  "sessions.change.everywhere": [
    "sessions.read",
    "sessions.change",
    "sessions.read.everywhere",
    "sessions.change.everywhere",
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
  "artifacts.read": ["artifacts.read"],
  "artifacts.change": ["artifacts.read", "artifacts.change"],
  "artifacts.read.everywhere": ["artifacts.read", "artifacts.read.everywhere"],
  "artifacts.change.everywhere": [
    "artifacts.read",
    "artifacts.change",
    "artifacts.read.everywhere",
    "artifacts.change.everywhere",
  ],
  "records.read": ["records.read"],
  "records.change": ["records.read", "records.change"],
  "window.change": ["window.change"],
  "window.read.everywhere": ["window.read.everywhere"],
  "window.change.everywhere": [
    "window.change",
    "window.read.everywhere",
    "window.change.everywhere",
  ],
  "machines.read.everywhere": ["machines.read.everywhere"],
  "machines.change.everywhere": [
    "machines.read.everywhere",
    "machines.change.everywhere",
  ],
  "terminals.read.everywhere": ["terminals.read.everywhere"],
  "terminals.change.everywhere": [
    "terminals.read.everywhere",
    "terminals.change.everywhere",
  ],
  "sharing.read": ["sharing.read"],
  "sharing.change": ["sharing.read", "sharing.change"],
  "sharing.read.everywhere": ["sharing.read", "sharing.read.everywhere"],
  "sharing.change.everywhere": [
    "sharing.read",
    "sharing.change",
    "sharing.read.everywhere",
    "sharing.change.everywhere",
  ],
  "voice.read.everywhere": ["voice.read.everywhere"],
  "voice.change.everywhere": ["voice.read.everywhere", "voice.change.everywhere"],
  "usage.read.everywhere": ["usage.read.everywhere"],
  "usage.change.everywhere": ["usage.read.everywhere", "usage.change.everywhere"],
  "agents.read": ["agents.read"],
  "agents.change.everywhere": ["agents.read", "agents.change.everywhere"],
  "projects.read": ["projects.read"],
  "projects.change": ["projects.read", "projects.change"],
  "projects.read.everywhere": ["projects.read", "projects.read.everywhere"],
  "projects.change.everywhere": [
    "projects.read",
    "projects.change",
    "projects.read.everywhere",
    "projects.change.everywhere",
  ],
  "compute.read.everywhere": ["compute.read.everywhere"],
  "compute.change.everywhere": ["compute.read.everywhere", "compute.change.everywhere"],
  "simulators.read.everywhere": ["simulators.read.everywhere"],
  "simulators.change.everywhere": [
    "simulators.read.everywhere",
    "simulators.change.everywhere",
  ],
  "workflows.read.everywhere": ["workflows.read.everywhere"],
  "workflows.change.everywhere": [
    "workflows.read.everywhere",
    "workflows.change.everywhere",
  ],
  "messages.read.everywhere": ["messages.read.everywhere"],
}

export const GIVEN: Readonly<Record<GatewayAsk, readonly GatewayAsk[]>> = {
  ...GIVEN_IN_PART,
  everything: [...(Object.keys(GIVEN_IN_PART) as GatewayAsk[]), "everything"],
}

export function given(name: AskName): readonly AskName[] {
  return gatewayAsk(name) ? GIVEN[name] : [name]
}

export function offWith<Name extends AskName>(
  asks: readonly Name[],
  off: readonly AskName[],
): Name[] {
  return asks.filter((ask) => given(ask).some((name) => off.includes(name)))
}

export function heldAsks(
  asks: readonly AskName[],
  off: readonly AskName[],
): readonly AskName[] {
  const without = offWith(asks, off)
  return asks.filter((ask) => !without.includes(ask)).flatMap(given)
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

export function groupsApart(
  asks: readonly AskName[],
  off: readonly AskName[],
  apart: readonly string[] = [],
): string[] {
  const normal = asks.filter((name) => !isCritical(name))
  return unique(normal.map(askGroup)).filter(
    (group) =>
      apart.includes(group) ||
      new Set(
        normal
          .filter((name) => askGroup(name) === group)
          .map((name) => off.includes(name)),
      ).size > 1,
  )
}

export interface ToolLine {
  readonly name: string
  readonly description: string
  readonly everywhere: boolean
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
      readonly apart: readonly string[]
      readonly place: "sidebar" | undefined
      readonly placeOn: boolean
      readonly trust: Trust
      readonly tools: readonly ToolLine[]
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
      readonly tools: readonly ToolLine[]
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
      readonly tools: readonly ToolLine[]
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

function turned(state: SheetState, names: readonly AskName[], on: boolean): SheetState {
  if (state.kind !== "open") return state
  const { asks } = state
  const asked = names.filter((name) => asks.includes(name))
  if (asked.length === 0) return state
  const off = asked.reduce<readonly AskName[]>(
    (left, name) => offAfter(asks, left, name, on),
    state.off,
  )
  return { ...state, off, apart: groupsApart(asks, off, state.apart) }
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
      const off = offWith(asks, asks.filter(startsOff))
      return {
        kind: "open",
        seq: event.seq,
        purpose: "setup",
        appId: event.appId,
        digest: event.digest,
        asks,
        unknown,
        off,
        apart: groupsApart(asks, off),
        place: event.place,
        placeOn: event.place !== undefined,
        trust: event.trust,
        tools: event.tools,
      }
    }
    case "openUpdate": {
      const opened = sheetReducer(state, { ...event, type: "open", place: undefined })
      if (opened.kind !== "open") return opened
      const off = offWith(
        opened.asks,
        opened.asks.filter((name) => event.off.includes(name)),
      )
      return {
        ...opened,
        purpose: "update",
        off,
        apart: groupsApart(opened.asks, off),
      }
    }
    case "turn":
      return turned(state, [event.name], event.on)
    case "turnGroup":
      return turned(state, event.names, event.on)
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
  local: "A local app. Nessa hasn’t checked it.",
  blocked: "Blocked by your team",
}

export function trustWords(trust: Trust): string {
  return TRUST_WORDS[trust]
}

export function offBeforeUpdate(
  gateway: {
    readonly turnedOff: readonly GatewayAsk[]
  },
  computer: {
    readonly requested: readonly string[]
    readonly granted: readonly string[]
  },
): readonly AskName[] {
  return [
    ...gateway.turnedOff,
    ...computer.requested
      .filter(computerAsk)
      .filter((name) => !computer.granted.includes(name)),
  ]
}

export const unfinishedSetup = "Setup didn’t finish"

export type SetupStepName = "row" | "project" | "live"

export function setupIsLive(
  setup: { readonly step: SetupStepName } | undefined,
): boolean {
  return setup === undefined || setup.step === "live"
}
