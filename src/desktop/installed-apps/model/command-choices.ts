import {
  chordEvent,
  chordOf,
  matchesChord,
  type Chord,
  type ChordEvent,
} from "../../model/keyboard"
import type {
  ChatCommandGroup,
  CommandShortcut,
} from "../../workspace/model/chat-command"
import type { DeclaredCommandGroup } from "./chat-commands"

export const MAX_COMMAND_BUTTONS = 3

export interface CommandRef {
  readonly appId: string
  readonly command: string
}

export interface CommandChoice extends CommandRef {
  readonly button: boolean
  readonly shortcut?: Chord
}

export interface NamedChord {
  readonly name: string
  readonly chord: Chord
}

export const commandName = (
  { title }: { readonly title: string },
  { appName }: { readonly appName: string },
) => `${appName}: ${title}`

const letterOrDigit = /^(Key[A-Z]|Digit[0-9])$/

export function assignableChord(event: ChordEvent, mac: boolean): Chord | undefined {
  const chord = chordOf(event, mac)
  if (!chord?.command || chord.control || !letterOrDigit.test(chord.code))
    return undefined
  return (mac ? chord.shift || chord.alt : chord.shift && !chord.alt) ? chord : undefined
}

const isRecord = (value: unknown): value is Readonly<Record<string, unknown>> =>
  typeof value === "object" && value !== null && !Array.isArray(value)

const own = (value: Readonly<Record<string, unknown>>, key: string): unknown =>
  Object.hasOwn(value, key) ? value[key] : undefined

function storedChord(value: unknown, mac: boolean): Chord | undefined {
  if (!isRecord(value)) return undefined
  const code = own(value, "code")
  if (typeof code !== "string") return undefined
  const chord = {
    code,
    command: own(value, "command") === true,
    shift: own(value, "shift") === true,
    alt: own(value, "alt") === true,
  }
  return assignableChord(chordEvent(chord, mac), mac)
}

export function parseCommandChoices(
  stored: unknown,
  mac: boolean,
): readonly CommandChoice[] {
  if (typeof stored !== "string") return []
  let read: unknown
  try {
    read = JSON.parse(stored)
  } catch {
    return []
  }
  if (!Array.isArray(read)) return []
  return read.reduce<readonly CommandChoice[]>((choices, each: unknown) => {
    if (!isRecord(each)) return choices
    const appId = own(each, "appId")
    const command = own(each, "command")
    if (typeof appId !== "string" || typeof command !== "string") return choices
    return withChoice(
      choices,
      { appId, command },
      {
        button: own(each, "button") === true,
        shortcut: storedChord(own(each, "shortcut"), mac),
      },
    )
  }, [])
}

const isFor =
  ({ appId, command }: CommandRef) =>
  (choice: CommandRef) =>
    choice.appId === appId && choice.command === command

export function withChoice(
  choices: readonly CommandChoice[],
  ref: CommandRef,
  change: Partial<Pick<CommandChoice, "button" | "shortcut">>,
): readonly CommandChoice[] {
  const before = choices.find(isFor(ref)) ?? { ...ref, button: false }
  const { appId, command, button, shortcut } = { ...before, ...change }
  const rest = choices.filter((choice) => !isFor(ref)(choice))
  if (!button && shortcut === undefined) return rest
  return [...rest, { appId, command, button, ...(shortcut ? { shortcut } : {}) }]
}

function holderIn(
  chord: Chord,
  held: readonly NamedChord[],
  mac: boolean,
): string | undefined {
  const pressed = chordEvent(chord, mac)
  return held.find((each) => matchesChord(pressed, each.chord, mac))?.name
}

export function chosenCommands(
  groups: readonly DeclaredCommandGroup[],
  choices: readonly CommandChoice[],
  held: readonly NamedChord[],
  mac: boolean,
): readonly ChatCommandGroup[] {
  const taken = [...held]
  let buttons = 0
  return groups.map((group) => ({
    ...group,
    commands: group.commands.map((command) => {
      const choice = choices.find(isFor({ appId: group.appId, command: command.id }))
      const button = choice?.button === true && buttons < MAX_COMMAND_BUTTONS
      if (button) buttons += 1
      const shown = {
        ...command,
        button,
        ...(choice?.button === true && !button ? { buttonWaits: true as const } : {}),
      }
      if (choice?.shortcut === undefined) return shown
      const chord = choice.shortcut
      const heldBy = holderIn(chord, taken, mac)
      if (heldBy === undefined) taken.push({ name: commandName(command, group), chord })
      const shortcut: CommandShortcut =
        heldBy === undefined ? { chord } : { chord, heldBy }
      return { ...shown, shortcut }
    }),
  }))
}

export function buttonsShown(groups: readonly ChatCommandGroup[]): number {
  return groups.flatMap((group) => group.commands).filter((command) => command.button)
    .length
}

export function shortcutHolder(
  chord: Chord,
  ref: CommandRef,
  groups: readonly ChatCommandGroup[],
  held: readonly NamedChord[],
  mac: boolean,
): string | undefined {
  const others = groups.flatMap(({ appId, appName, commands }) =>
    commands.flatMap(({ id, title, shortcut }) =>
      shortcut === undefined ||
      shortcut.heldBy !== undefined ||
      isFor(ref)({ appId, command: id })
        ? []
        : [{ name: commandName({ title }, { appName }), chord: shortcut.chord }],
    ),
  )
  return holderIn(chord, [...held, ...others], mac)
}
