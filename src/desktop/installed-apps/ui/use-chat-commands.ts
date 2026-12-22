import { useContext, useMemo } from "react"
import { hasNativeHost } from "../../../host"
import { isMac } from "../../adapters/platform"
import { closeKeys, pageKeys, tabKeyNames } from "../../issues/ui/tab-keys"
import { computerChords } from "../../model/computer-chords"
import { shortcutNames, workspaceShortcuts } from "../../workspace/ui/layouts/shortcuts"
import type { ChatCommands } from "../../workspace/ui/chat-commands"
import { useCommandChoices } from "../adapters/command-choices"
import { useSummonChord } from "../adapters/summon-chord"
import { chatCommandGroups } from "../model/chat-commands"
import { chosenCommands, type NamedChord } from "../model/command-choices"
import { InstalledAppsContext } from "./installed-apps-context"

const boundHere: readonly NamedChord[] = [
  ...workspaceShortcuts.map(({ command, chord }) => ({
    name: shortcutNames[command],
    chord,
  })),
  ...[...pageKeys, ...closeKeys[hasNativeHost() ? "window" : "browser"]].map(
    ({ command, chord }) => ({ name: tabKeyNames[command], chord }),
  ),
  ...computerChords(isMac),
]

export function useHeldChords(): readonly NamedChord[] {
  const summon = useSummonChord()
  return useMemo(
    () =>
      summon
        ? [...boundHere, { name: "Show or hide Nessa Panel", chord: summon }]
        : boundHere,
    [summon],
  )
}

export function useChatCommands(): ChatCommands {
  const { listing, pickedCommands } = useContext(InstalledAppsContext)
  const choices = useCommandChoices()
  const held = useHeldChords()
  return useMemo(
    () => ({
      groups:
        listing.kind === "ready"
          ? chosenCommands(chatCommandGroups(listing.apps), choices, held, isMac)
          : [],
      pick: pickedCommands.pick,
    }),
    [listing, choices, held, pickedCommands],
  )
}
