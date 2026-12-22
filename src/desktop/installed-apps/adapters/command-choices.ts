import { isMac } from "../../adapters/platform"
import { storedPreference } from "../../adapters/stored-preference"
import {
  parseCommandChoices,
  withChoice,
  type CommandChoice,
  type CommandRef,
} from "../model/command-choices"

const preference = storedPreference<readonly CommandChoice[]>({
  key: "nessa.desktop.plugin-commands",
  event: "nessa:desktop-plugin-commands",
  parse: (stored) => parseCommandChoices(stored, isMac),
  serialize: JSON.stringify,
})

export function useCommandChoices(): readonly CommandChoice[] {
  return preference.usePreference()[0]
}

export function chooseForCommand(
  ref: CommandRef,
  change: Parameters<typeof withChoice>[2],
): void {
  preference.choose(withChoice(preference.current(), ref, change))
}
