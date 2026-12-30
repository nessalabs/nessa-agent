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
  parse: parseFeatureSettings,
  serialize: serializeFeatureSettings,
})

export function changeFeatures(change: FeatureChange): void {
  appModePreference.choose(applyFeatureChange(appModePreference.current(), change))
}

function follow(
  reads: (settings: FeatureSettings) => boolean,
  listener: (on: boolean) => void,
): () => void {
  let on = reads(appModePreference.current())
  listener(on)
  return appModePreference.follow((settings) => {
    const next = reads(settings)
    if (next === on) return
    on = next
    listener(on)
  })
}

export const followFeature = (id: AppFeatureId, listener: (on: boolean) => void) =>
  follow((settings) => featureOn(settings, id), listener)

export const followSimpleMode = (listener: (isSimple: boolean) => void) =>
  follow(({ mode }) => mode === "simple", listener)

export function useFeatureSettings(): FeatureSettings {
  return appModePreference.usePreference()[0]
}

export function useFeature(id: AppFeatureId): boolean {
  return featureOn(useFeatureSettings(), id)
}
