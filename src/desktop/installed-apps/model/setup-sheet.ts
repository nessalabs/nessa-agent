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
  "sessions.read": { label: "Read its own chats", group: "Its chats", critical: false },
  "sessions.change": {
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
  "artifacts.read": {
    label: "Read its project’s artifacts",
    group: "Its project",
    critical: false,
  },
  "artifacts.change": {
    label: "Read, change and delete its artifacts",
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
  "sharing.read": {
    label: "See who its project and chats are shared with",
    group: "Its project",
    critical: false,
  },
  "sharing.change": {
    label: "Share its project and chats with people and groups",
    group: "Its project",
    critical: false,
  },
  "window.change": {
    label: "Open chats and web pages in Nessa’s window",
    group: "Nessa’s window",
    critical: false,
  },
  everything: everywhere(
    "Allow everything",
    "It can use every permission, now and later, run any program on this computer, share your chats and projects with others, rent machines with your money, and start agents that act without asking you. Nessa’s passwords, keys, sign-in, other plugins and its own permissions stay closed",
  ),
  "projects.read": {
    label: "See its project’s rules and what changed in its files",
    group: "Its project",
    critical: false,
  },
  "projects.change": {
    label: "Change its project’s settings and read all its files",
    group: "Its project",
    critical: false,
  },
  "projects.read.everywhere": everywhere(
    "See all your projects",
    "It can see their folders, instructions and rules, and what changed in their files",
  ),
  "projects.change.everywhere": everywhere(
    "Change all your projects",
    "It can make a project in any folder on this computer, read every file in your projects, change their settings, and write instructions that agents follow as yours",
  ),
  "agents.read": {
    label: "See your agents, their models and setup",
    group: "Your agents",
    critical: false,
  },
  "agents.change.everywhere": everywhere(
    "Change your agents",
    "It can turn agents on and off, have them run any program on this computer, let their own hooks approve actions without asking you, and restart the gateway, stopping all turns",
  ),
  "sessions.read.everywhere": everywhere("Read all your chats"),
  "sessions.change.everywhere": everywhere(
    "Use all your chats",
    "It can read, start, message and stop any chat, even one whose agent has full access to this computer",
  ),
  "issues.read.everywhere": everywhere("Read issues in all your projects"),
  "issues.change.everywhere": everywhere(
    "Read issues in all your projects and open new ones",
  ),
  "window.read.everywhere": everywhere(
    "See what is open in Nessa’s window",
    "It can see which chats, terminals, plugins and side panels are open, and where",
  ),
  "window.change.everywhere": everywhere(
    "Arrange Nessa’s window",
    "It can see what is open, open and close side panels and the chats it may read, and switch views while you work",
  ),
  "artifacts.read.everywhere": everywhere("Read all your artifacts"),
  "artifacts.change.everywhere": everywhere(
    "Use all your artifacts",
    "It can read, edit, comment on and delete any of them",
  ),
  "machines.read.everywhere": everywhere(
    "See your computers and cloud boxes",
    "It can see this computer’s name, system, load and disks, the address it is reached at, your other computers and cloud boxes, and how much is running",
  ),
  "machines.change.everywhere": everywhere(
    "Manage your computers and cloud boxes",
    "It can see all of them, wake, stop, rename or delete a cloud box for good, choose the cloud new work runs on, and forget a computer you added",
  ),
  "terminals.read.everywhere": everywhere(
    "Read all your terminals",
    "It can read everything typed and printed in each terminal you have open, passwords and keys shown there included",
  ),
  "terminals.change.everywhere": everywhere(
    "Run commands on this computer",
    "It can open a terminal, read and type into any of yours, and close them. A command can do anything you can do on this computer, and Nessa asks no more",
  ),
  "sharing.read.everywhere": everywhere(
    "See who you share with",
    "It can see who each of your chats and projects is shared with, the titles of what others share with you, and the people and groups you could share with",
  ),
  "sharing.change.everywhere": everywhere(
    "Share your chats and projects",
    "It can see everything the permission to see who you share with shows, give anyone in your team access to any of your chats or projects, and take it away",
  ),
  "voice.read.everywhere": everywhere(
    "See whether voice calls are set up",
    "It can see whether a voice key is saved and which model a call uses, never the key",
  ),
  "voice.change.everywhere": everywhere(
    "Start voice calls on your key",
    "It can start calls about the chats it may change, billed to your saved voice key. It gets a pass that starts calls for one minute, never the key itself, and a call can go on after that",
  ),
  "usage.read.everywhere": everywhere(
    "See all tokens and spend",
    "It can see who used what in which chat, how much each person got done, and your cost limits",
  ),
  "usage.change.everywhere": everywhere(
    "See all tokens and spend, and change cost limits",
    "It can see who used what in which chat and how much each person got done, and set, raise or remove any cost limit",
  ),
  "compute.read.everywhere": everywhere(
    "See your rented machines",
    "It can see which accounts you rent machines with, what runs there, what their jobs wrote, and what machines cost",
  ),
  "compute.change.everywhere": everywhere(
    "Rent machines with your money",
    "It can rent machines on your Boat, Modal and Lambda accounts, which costs you money until they stop, run any program on every one of them, and stop them",
  ),
  "simulators.read.everywhere": everywhere(
    "See your iOS simulators",
    "It can see which simulators this Mac has and read what is on the screen of one that is on",
  ),
  "simulators.change.everywhere": everywhere(
    "Use your iOS simulators",
    "It can install iOS, a simulator and the helper they need, which downloads several gigabytes, start and stop any simulator on this Mac, read its screen, and tap, type and press buttons in any app there, also one you are signed in to",
  ),
  "messages.read.everywhere": everywhere(
    "Read your text messages",
    "It can read every message in Messages on this Mac, iMessage and SMS, also codes that sites text you, see who wrote it and which you have not read, and find names, numbers and addresses in your Contacts. macOS asks for Full Disk Access for it, which goes to the small app Nessa Messages",
  ),
  "workflows.read.everywhere": everywhere(
    "See your workflows",
    "It can see every workflow you have, each run of it, and what every step gave",
  ),
  "workflows.change.everywhere": everywhere(
    "Change and run your workflows",
    "It can make, change and delete any workflow, start and stop runs, answer their questions as you, and so have your agents do any work a step asks for",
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

function given(name: AskName): readonly AskName[] {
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

interface AskGroup {
  readonly name: string
  readonly lines: AskLine[]
}

function groupsOf(normal: readonly AskLine[]): AskGroup[] {
  const groups: AskGroup[] = []
  for (const line of normal) {
    const group = groups.find((each) => each.name === line.facts.group)
    if (group) group.lines.push(line)
    else groups.push({ name: line.facts.group, lines: [line] })
  }
  return groups
}

export function groupsApart(
  asks: readonly AskName[],
  off: readonly AskName[],
  apart: readonly string[] = [],
): string[] {
  return groupsOf(asksByWeight(asks).normal)
    .filter(
      ({ name, lines }) =>
        apart.includes(name) ||
        new Set(lines.map((line) => off.includes(line.name))).size > 1,
    )
    .map(({ name }) => name)
}

export function sheetLayout(
  asks: readonly AskName[],
  apart: readonly string[] = [],
): SheetLayout {
  const { critical, normal } = asksByWeight(asks)
  if (normal.length <= FOLD_AFTER)
    return { critical, normal: { kind: "flat", lines: normal } }
  const groups = groupsOf(normal).flatMap(({ name, lines }) =>
    apart.includes(name)
      ? lines.map((line) => ({ name, lines: [line] }))
      : { name, lines },
  )
  return { critical, normal: { kind: "groups", groups } }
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
