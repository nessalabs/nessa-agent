import {
  askGroup,
  computerAsk,
  gatewayAsk,
  given,
  isCritical,
  type AskName,
  type ComputerAsk,
  type GatewayAsk,
} from "./setup-sheet"

interface AskWords {
  readonly label: string
  readonly detail?: string
}

export interface AskFacts extends AskWords {
  readonly group: string
  readonly critical: boolean
}

const GATEWAY_WORDS: Readonly<Record<GatewayAsk, AskWords>> = {
  "sessions.read": { label: "Read its own chats" },
  "sessions.change": {
    label: "Read, start and message its own chats",
  },
  "issues.read": {
    label: "Read its project’s issues",
  },
  "issues.change": {
    label: "Read its project’s issues and open new ones",
  },
  "artifacts.read": {
    label: "Read its project’s artifacts",
  },
  "artifacts.change": {
    label: "Read, change and delete its artifacts",
  },
  "records.read": {
    label: "Read the data it keeps",
  },
  "records.change": {
    label: "Keep data for itself and its agents",
  },
  "sharing.read": {
    label: "See who its project and chats are shared with",
  },
  "sharing.change": {
    label: "Share its project and chats with people and groups",
  },
  "window.change": {
    label: "Open chats and web pages in Nessa’s window",
  },
  everything: {
    label: "Allow everything",
    detail:
      "It can use every permission, now and later, run any program on this computer, share your chats and projects with others, rent machines with your money, and start agents that act without asking you. Nessa’s passwords, keys, sign-in, other plugins and its own permissions stay closed",
  },
  "projects.read": {
    label: "See its project’s rules and what changed in its files",
  },
  "projects.change": {
    label: "Change its project’s settings and read all its files",
  },
  "projects.read.everywhere": {
    label: "See all your projects",
    detail:
      "It can see their folders, instructions and rules, and what changed in their files",
  },
  "projects.change.everywhere": {
    label: "Change all your projects",
    detail:
      "It can make a project in any folder on this computer, read every file in your projects, change their settings, and write instructions that agents follow as yours",
  },
  "agents.read": {
    label: "See your agents, their models and setup",
  },
  "agents.change.everywhere": {
    label: "Change your agents",
    detail:
      "It can turn agents on and off, have them run any program on this computer, let their own hooks approve actions without asking you, and restart the gateway, stopping all turns",
  },
  "sessions.read.everywhere": { label: "Read all your chats" },
  "sessions.change.everywhere": {
    label: "Use all your chats",
    detail:
      "It can read, start, message and stop any chat, even one whose agent has full access to this computer",
  },
  "issues.read.everywhere": { label: "Read issues in all your projects" },
  "issues.change.everywhere": {
    label: "Read issues in all your projects and open new ones",
  },
  "window.read.everywhere": {
    label: "See what is open in Nessa’s window",
    detail:
      "It can see which chats, terminals, plugins and side panels are open, and where",
  },
  "window.change.everywhere": {
    label: "Arrange Nessa’s window",
    detail:
      "It can see what is open, open and close side panels and the chats it may read, and switch views while you work",
  },
  "artifacts.read.everywhere": { label: "Read all your artifacts" },
  "artifacts.change.everywhere": {
    label: "Use all your artifacts",
    detail: "It can read, edit, comment on and delete any of them",
  },
  "machines.read.everywhere": {
    label: "See your computers and cloud boxes",
    detail:
      "It can see this computer’s name, system, load and disks, the address it is reached at, your other computers and cloud boxes, and how much is running",
  },
  "machines.change.everywhere": {
    label: "Manage your computers and cloud boxes",
    detail:
      "It can see all of them, wake, stop, rename or delete a cloud box for good, choose the cloud new work runs on, and forget a computer you added",
  },
  "terminals.read.everywhere": {
    label: "Read all your terminals",
    detail:
      "It can read everything typed and printed in each terminal you have open, passwords and keys shown there included",
  },
  "terminals.change.everywhere": {
    label: "Run commands on this computer",
    detail:
      "It can open a terminal, read and type into any of yours, and close them. A command can do anything you can do on this computer, and Nessa asks no more",
  },
  "sharing.read.everywhere": {
    label: "See who you share with",
    detail:
      "It can see who each of your chats and projects is shared with, the titles of what others share with you, and the people and groups you could share with",
  },
  "sharing.change.everywhere": {
    label: "Share your chats and projects",
    detail:
      "It can see everything the permission to see who you share with shows, give anyone in your team access to any of your chats or projects, and take it away",
  },
  "voice.read.everywhere": {
    label: "See whether voice calls are set up",
    detail:
      "It can see whether a voice key is saved and which model a call uses, never the key",
  },
  "voice.change.everywhere": {
    label: "Start voice calls on your key",
    detail:
      "It can start calls about the chats it may change, billed to your saved voice key. It gets a pass that starts calls for one minute, never the key itself, and a call can go on after that",
  },
  "usage.read.everywhere": {
    label: "See all tokens and spend",
    detail:
      "It can see who used what in which chat, how much each person got done, and your cost limits",
  },
  "usage.change.everywhere": {
    label: "See all tokens and spend, and change cost limits",
    detail:
      "It can see who used what in which chat and how much each person got done, and set, raise or remove any cost limit",
  },
  "compute.read.everywhere": {
    label: "See your rented machines",
    detail:
      "It can see which accounts you rent machines with, what runs there, what their jobs wrote, and what machines cost",
  },
  "compute.change.everywhere": {
    label: "Rent machines with your money",
    detail:
      "It can rent machines on your Boat, Modal and Lambda accounts, which costs you money until they stop, run any program on every one of them, and stop them",
  },
  "simulators.read.everywhere": {
    label: "See your iOS simulators",
    detail:
      "It can see which simulators this Mac has and read what is on the screen of one that is on",
  },
  "simulators.change.everywhere": {
    label: "Use your iOS simulators",
    detail:
      "It can install iOS, a simulator and the helper they need, which downloads several gigabytes, start and stop any simulator on this Mac, read its screen, and tap, type and press buttons in any app there, also one you are signed in to",
  },
  "messages.read.everywhere": {
    label: "Read your text messages",
    detail:
      "It can read every message in Messages on this Mac, iMessage and SMS, also codes that sites text you, see who wrote it and which you have not read, and find names, numbers and addresses in your Contacts. macOS asks for Full Disk Access for it, which goes to the small app Nessa Messages",
  },
  "workflows.read.everywhere": {
    label: "See your workflows",
    detail:
      "It can see every workflow you have, each run of it, and what every step gave",
  },
  "workflows.change.everywhere": {
    label: "Change and run your workflows",
    detail:
      "It can make, change and delete any workflow, start and stop runs, answer their questions as you, and so have your agents do any work a step asks for",
  },
}

const COMPUTER_WORDS: Readonly<Record<ComputerAsk, AskWords>> = {
  notifications: {
    label: "Show notifications",
  },
  tray: {
    label: "Keep an item in the menu bar",
  },
  localCode: {
    label: "Run programs on this computer",
  },
}

export const FOLD_AFTER = 5

export const CRITICAL_WORDS = "Only if you trust where it came from"

const UNKNOWN_WORDS = "This version of Nessa doesn’t know it"

export function askFacts(name: AskName): AskFacts {
  return {
    ...(gatewayAsk(name) ? GATEWAY_WORDS[name] : COMPUTER_WORDS[name]),
    group: askGroup(name),
    critical: isCritical(name),
  }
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
