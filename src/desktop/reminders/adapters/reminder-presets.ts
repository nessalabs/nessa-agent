import { storedPreference } from "../../adapters/stored-preference"
import { readPresets } from "../model/times"

const presets = storedPreference({
  key: "nessa.desktop.reminder-presets",
  parse: readPresets,
  serialize: (value) => JSON.stringify(value),
})

export const useReminderPresets = presets.usePreference
