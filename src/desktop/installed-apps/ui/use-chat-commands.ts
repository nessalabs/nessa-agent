import { useContext, useMemo } from "react"
import { isMac } from "../../adapters/platform"
import { closeKeys, pageKeys, tabKeyNames } from "../../issues/ui/tab-keys"
import { computerChords } from "../../model/computer-chords"
import { shortcutNames, workspaceShortcuts } from "../../workspace/ui/layouts/shortcuts"
import type { ChatCommands } from "../../workspace/ui/chat-commands"
import { useCommandChoices } from "../adapters/command-choices"
import { chatCommandGroups } from "../model/chat-commands"
import { chosenCommands, type NamedChord } from "../model/command-choices"
import { InstalledAppsContext } from "./installed-apps-context"

export const heldChords: readonly NamedChord[] = [
  ...workspaceShortcuts.map(({ command, chord }) => ({
    name: shortcutNames[command],
    chord,
  })),
  ...[...pageKeys, ...closeKeys.window, ...closeKeys.browser].map(
    ({ command, chord }) => ({ name: tabKeyNames[command], chord }),
  ),
  ...computerChords(isMac),
]

export function useChatCommands(): ChatCommands {
  const { listing, pickedCommands } = useContext(InstalledAppsContext)
  const choices = useCommandChoices()
  return useMemo(
    () => ({
      groups:
        listing.kind === "ready"
          ? chosenCommands(chatCommandGroups(listing.apps), choices, heldChords, isMac)
          : [],
      pick: pickedCommands.pick,
    }),
    [listing, choices, pickedCommands],
  )
}
