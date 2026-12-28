import { page, type PlayContext } from "@nessalabs/lightbox"
import type { Chord } from "../model/keyboard"
import {
  setting,
  settingsCategories,
  settingsCategory,
  settingsTab,
} from "../settings/model/settings-catalogue"
import { workspaceShortcuts } from "../workspace/ui/layouts/shortcuts"
import type { ShortcutCommand } from "../workspace/ui/workspace-frame"

const codeKeys: Readonly<Record<string, string>> = {
  Backslash: "\\",
  BracketLeft: "[",
  BracketRight: "]",
  Comma: ",",
  Period: ".",
  Slash: "/",
}

function chordKey(chord: Chord): string {
  const letter = /^Key([A-Z])$/.exec(chord.code)?.[1]?.toLowerCase()
  const digit = /^Digit([0-9])$/.exec(chord.code)?.[1]
  const name =
    letter ??
    digit ??
    (Object.hasOwn(codeKeys, chord.code) ? codeKeys[chord.code] : chord.code)
  return [
    chord.control ? "Control" : "",
    chord.alt ? "Alt" : "",
    chord.shift ? "Shift" : "",
    chord.command ? "Mod" : "",
    name,
  ]
    .filter(Boolean)
    .join("+")
}

export function keyFor(command: ShortcutCommand): string {
  const binding = workspaceShortcuts.find((each) => each.command === command)
  if (!binding) throw new Error(`No shortcut runs ${command}`)
  return chordKey(binding.chord)
}

export const desktop = (query = "") =>
  page(`/desktop.html${query}`, { height: 800, ready: ".workspace-window" })

const exactly = (label: string) =>
  new RegExp(`^\\s*${label.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")}\\s*$`)

export async function openSettings(
  { key, click, find, has }: PlayContext,
  category: string,
  tab?: string,
): Promise<void> {
  if (!has("#settings-panel")) await key("Mod+,")
  const match = settingsCategories.find((each) => each.label === category)
  if (match && match.scope !== "general") {
    await click(`.settings-scope[data-scope="${match.scope}"]`)
  }
  await click({
    text: exactly(category),
    among: ".settings-nav-item:not(.settings-result)",
  })
  if (tab && has(".settings-tabs"))
    await click({ text: exactly(tab), among: '.settings-tabs [role="tab"]' })
  await find("#settings-panel")
}

export async function openChat(
  { press, find }: PlayContext,
  title: RegExp,
): Promise<void> {
  await press(title)
  await find({ text: title, among: ".workspace-pane h1, .workspace-pane h2" })
}

export async function advancedMode(context: PlayContext): Promise<void> {
  const tab = settingsTab(setting("advanced-mode").tab)
  await openSettings(context, settingsCategory("advanced").label, tab.label)
  const label = await context.find({
    text: setting("advanced-mode").label,
    among: "#settings-panel *",
  })
  let row: HTMLElement | null = label
  while (row && !row.querySelector('[role="switch"]')) row = row.parentElement
  const toggle = row?.querySelector<HTMLElement>('[role="switch"]')
  if (!toggle) throw new Error("The Advanced mode switch is not there")
  if (toggle.getAttribute("aria-checked") !== "true") await context.click(toggle)
  await context.find("#settings-panel [data-feature]")
}

export async function pickLayout(context: PlayContext, layout: string): Promise<void> {
  await openSettings(
    context,
    settingsCategory("workspace").label,
    settingsTab("layout").label,
  )
  await context.click('#settings-panel [aria-haspopup="menu"]')
  await context.click({
    text: exactly(layout),
    among: '[role="menuitemradio"], [role="option"], [role="menuitem"]',
  })
  await context.press("Back to nessa Studio")
  await context.gone("#settings-panel")
}
