import { parseIconFamily } from "../model/icon-family"
import { storedPreference } from "./stored-preference"

const iconFamilyPreference = storedPreference({
  key: "nessa.desktop.icon-family",
  event: "nessa:desktop-icon-family",
  parse: parseIconFamily,
})

export const useIconFamilyPreference = iconFamilyPreference.usePreference
