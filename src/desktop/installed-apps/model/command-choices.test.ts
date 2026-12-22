import { describe, expect, it } from "vitest"
import type { Chord } from "../../model/keyboard"
import { chordEvent } from "../../model/keyboard"
import { computerChords } from "../../model/computer-chords"
import type { DeclaredCommandGroup } from "./chat-commands"
import {
  assignableChord,
  buttonsShown,
  chosenCommands,
  parseCommandChoices,
  shortcutHolder,
  withChoice,
  type CommandChoice,
} from "./command-choices"

const group = (appId: string, ...ids: readonly string[]): DeclaredCommandGroup => ({
  appId,
  appName: appId.toUpperCase(),
  commands: ids.map((id) => ({
    id,
    title: `Do ${id}`,
    view: { appId, view: "aside" },
    opens: "beside",
  })),
})
const y: Chord = { code: "KeyY", command: true, shift: true }
const u: Chord = { code: "KeyU", command: true, shift: true }
const on = (appId: string, command: string, shortcut?: Chord): CommandChoice => ({
  appId,
  command,
  button: true,
  ...(shortcut ? { shortcut } : {}),
})
const shortcuts = (groups: ReturnType<typeof chosenCommands>) =>
  groups.flatMap((each) => each.commands.map(({ shortcut }) => shortcut))
const buttons = (groups: ReturnType<typeof chosenCommands>) =>
  groups.flatMap((each) =>
    each.commands.filter(({ button }) => button).map(({ id }) => id),
  )

describe("the buttons a person shows", () => {
  it("[PLUGCMD-005|unit|three-buttons-at-most] shows the first three listed and counts those", () => {
    const groups = chosenCommands(
      [group("a", "one", "two"), group("b", "three", "four")],
      [on("b", "four"), on("b", "three"), on("a", "two"), on("a", "one")],
      [],
      true,
    )
    expect(buttons(groups)).toEqual(["one", "two", "three"])
    expect(buttonsShown(groups)).toBe(3)
  })

  it("[PLUGCMD-005|unit|fourth-choice-waits] says which chosen button waits for room", () => {
    const groups = chosenCommands(
      [group("a", "one", "two", "three", "four", "five")],
      ["one", "two", "three", "four"].map((id) => on("a", id)),
      [],
      true,
    )
    expect(
      groups.flatMap((each) =>
        each.commands.filter(({ buttonWaits }) => buttonWaits).map(({ id }) => id),
      ),
    ).toEqual(["four"])
  })

  it("[PLUGCMD-005|unit|unlisted-command-has-no-button] ignores a choice for a command that is not listed", () => {
    const choices = [on("gone", "one", y), on("a", "gone", y), on("a", "two")]
    const groups = chosenCommands([group("a", "one", "two")], choices, [], true)
    expect(buttons(groups)).toEqual(["two"])
    expect(shortcutHolder(y, { appId: "a", command: "one" }, groups, [], true)).toBe(
      undefined,
    )
  })

  it("[PLUGCMD-005|unit|choice-is-kept] reads back what it stored", () => {
    const choices = [on("a", "one", y), on("b", "two")]
    expect(parseCommandChoices(JSON.stringify(choices), true)).toEqual([
      { ...choices[0], shortcut: { ...y, alt: undefined } },
      choices[1],
    ])
  })

  it.each([
    null,
    "",
    "{",
    "{}",
    "[1, null, []]",
    '[{"appId":"a"}]',
    '[{"appId":"a","command":"one"}]',
    '[{"appId":"a","command":"one","shortcut":{"code":"KeyC","command":true}}]',
  ])("[PLUGCMD-005|unit|choice-is-kept] reads %j as nothing chosen", (stored) => {
    expect(parseCommandChoices(stored, true)).toEqual([])
  })

  it("[PLUGCMD-005|unit|choice-is-kept] changes one part and forgets a command with none", () => {
    const one = { appId: "a", command: "one" }
    const both = withChoice(withChoice([], one, { button: true }), one, { shortcut: y })
    expect(both).toEqual([on("a", "one", y)])
    const shortcutOnly = withChoice(both, one, { button: false })
    expect(shortcutOnly).toEqual([{ ...one, button: false, shortcut: y }])
    expect(withChoice(shortcutOnly, one, { shortcut: undefined })).toEqual([])
  })
})

describe("the shortcut a person gives a command", () => {
  const pressed = (chord: Chord, mac: boolean) =>
    assignableChord(chordEvent(chord, mac), mac)

  it("[PLUGCMD-006|unit|shortcut-assigned] takes the command key with a second modifier and a letter or a digit", () => {
    expect(pressed(y, true)).toEqual(y)
    expect(pressed(y, false)).toEqual(y)
    const option: Chord = { code: "Digit7", command: true, alt: true }
    expect(pressed(option, true)).toEqual(option)
  })

  it.each<[string, Chord, boolean]>([
    ["one modifier", { code: "KeyY", command: true }, true],
    ["no command key", { code: "KeyY", shift: true, alt: true }, true],
    [
      "Control on a Mac",
      { code: "KeyY", command: true, shift: true, control: true },
      true,
    ],
    ["another key", { code: "Enter", command: true, shift: true }, true],
    ["Ctrl with Alt", { code: "KeyQ", command: true, alt: true }, false],
    ["AltGr with Shift", { code: "KeyQ", command: true, alt: true, shift: true }, false],
  ])("[PLUGCMD-006|unit|other-keys-refused] refuses %s", (_what, chord, mac) => {
    expect(pressed(chord, mac)).toBeUndefined()
  })

  it("[PLUGCMD-006|unit|other-keys-refused] refuses the Windows key", () => {
    expect(
      assignableChord({ ...chordEvent(y, false), metaKey: true }, false),
    ).toBeUndefined()
  })

  it("[PLUGCMD-006|unit|held-key-names-its-holder] names Nessa's command, the computer's or another plugin's", () => {
    const groups = chosenCommands(
      [group("a", "one", "two")],
      [on("a", "one", y)],
      [],
      true,
    )
    const two = { appId: "a", command: "two" }
    expect(shortcutHolder(y, two, groups, [], true)).toBe("A: Do one")
    expect(shortcutHolder(y, { appId: "a", command: "one" }, groups, [], true)).toBe(
      undefined,
    )
    expect(shortcutHolder(u, two, groups, [{ name: "New tab", chord: u }], true)).toBe(
      "New tab",
    )
    const redo: Chord = { code: "KeyZ", command: true, shift: true }
    for (const mac of [true, false])
      expect(shortcutHolder(redo, two, groups, computerChords(mac), mac)).toBe("Redo")
    const close: Chord = { code: "KeyW", command: true, shift: true }
    expect(shortcutHolder(close, two, groups, computerChords(true), true)).toBe(
      "Close Window",
    )
  })

  it("[PLUGCMD-006|unit|later-holder-wins] leaves a key to Nessa first and then to the first command listed", () => {
    const listed = [group("a", "one"), group("b", "two")]
    const choices = [on("b", "two", y), on("a", "one", y)]
    expect(shortcuts(chosenCommands(listed, choices, [], true))).toEqual([
      { chord: y },
      { chord: y, heldBy: "A: Do one" },
    ])
    expect(
      shortcuts(chosenCommands(listed, choices, [{ name: "New tab", chord: y }], true)),
    ).toEqual([
      { chord: y, heldBy: "New tab" },
      { chord: y, heldBy: "New tab" },
    ])
  })
})
