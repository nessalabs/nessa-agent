import {
  applyFeatureChange,
  featureOn,
  parseFeatureSettings,
  serializeFeatureSettings,
  type AppFeatureId,
  type FeatureChange,
  type FeatureSettings,
} from "../model/app-mode"
import { storedPreference } from "../../adapters/stored-preference"

const appModePreference = storedPreference<FeatureSettings>({
  key: "nessa.desktop.app-mode",
  event: "nessa:desktop-app-mode",
  parse: parseFeatureSettings,
  serialize: serializeFeatureSettings,
})

export function changeFeatures(change: FeatureChange): void {
  appModePreference.choose(applyFeatureChange(appModePreference.current(), change))
}

export function followFeature(
  id: AppFeatureId,
  listener: (on: boolean) => void,
): () => void {
  let on = featureOn(appModePreference.current(), id)
  listener(on)
  return appModePreference.follow((settings) => {
    const next = featureOn(settings, id)
    if (next === on) return
    on = next
    listener(on)
  })
}

export function useFeatureSettings(): FeatureSettings {
  return appModePreference.usePreference()[0]
}

export function useFeature(id: AppFeatureId): boolean {
  return featureOn(useFeatureSettings(), id)
}
