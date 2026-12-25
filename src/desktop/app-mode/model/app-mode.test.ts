import { describe, expect, it } from "vitest"
import {
  appFeatures,
  appPresets,
  applyFeatureChange,
  defaultFeatureSettings,
  featureOn,
  isAppFeature,
  parseFeatureSettings,
  presetShown,
  serializeFeatureSettings,
  type FeatureSettings,
} from "./app-mode"

const advanced: FeatureSettings = { mode: "advanced", picks: {} }

describe("app modes", () => {
  it("starts in Simple, which shows each feature as the table says", () => {
    expect(defaultFeatureSettings.mode).toBe("simple")
    for (const each of appFeatures)
      expect(featureOn(defaultFeatureSettings, each.id)).toBe(each.simple)
  })

  it("shows Advanced's default until the person picks otherwise", () => {
    expect(featureOn(advanced, "terminal-settings")).toBe(true)
    const off = applyFeatureChange(advanced, {
      kind: "feature",
      id: "terminal-settings",
      on: false,
    })
    expect(featureOn(off, "terminal-settings")).toBe(false)
    expect(advanced.picks).toEqual({})
  })

  it("keeps the picks while Simple is in force and brings them back with Advanced", () => {
    const picked = applyFeatureChange(advanced, {
      kind: "feature",
      id: "terminal-settings",
      on: false,
    })
    const simple = applyFeatureChange(picked, { kind: "mode", mode: "simple" })
    expect(featureOn(simple, "terminal-settings")).toBe(false)
    expect(simple.picks).toEqual({ "terminal-settings": false })
    const back = applyFeatureChange(simple, { kind: "mode", mode: "advanced" })
    expect(featureOn(back, "terminal-settings")).toBe(false)
  })

  it("drops a pick that matches Advanced's default", () => {
    const off = applyFeatureChange(advanced, {
      kind: "feature",
      id: "terminal-settings",
      on: false,
    })
    const on = applyFeatureChange(off, {
      kind: "feature",
      id: "terminal-settings",
      on: true,
    })
    expect(on.picks).toEqual({})
  })

  it("[APPMODE-002|unit|presets] a preset sets every switch, and is the one shown while they match", () => {
    expect(presetShown(advanced)).toBe("everything")
    for (const preset of appPresets) {
      const set = applyFeatureChange(advanced, { kind: "preset", id: preset.id })
      const on = appFeatures.filter(({ id }) => featureOn(set, id)).map(({ id }) => id)
      expect([...on].sort()).toEqual([...preset.features].sort())
      expect(presetShown(set)).toBe(preset.id)
      expect(parseFeatureSettings(serializeFeatureSettings(set))).toEqual(set)
      const own = applyFeatureChange(set, {
        kind: "feature",
        id: "simplified-composer",
        on: true,
      })
      expect(presetShown(own)).toBeUndefined()
    }
  })

  it("reads back what it stored", () => {
    const settings: FeatureSettings = {
      mode: "advanced",
      picks: { "terminal-settings": false },
    }
    expect(parseFeatureSettings(serializeFeatureSettings(settings))).toEqual(settings)
  })

  it("falls back entry by entry on what this build does not know", () => {
    expect(parseFeatureSettings(null)).toEqual(defaultFeatureSettings)
    expect(parseFeatureSettings("not json")).toEqual(defaultFeatureSettings)
    expect(parseFeatureSettings('"advanced"')).toEqual(defaultFeatureSettings)
    expect(
      parseFeatureSettings(
        JSON.stringify({
          mode: "expert",
          picks: { gone: true, "terminal-settings": "no", toString: false },
        }),
      ),
    ).toEqual(defaultFeatureSettings)
    expect(
      parseFeatureSettings(
        JSON.stringify({ mode: "advanced", picks: { "terminal-settings": false } }),
      ),
    ).toEqual({ mode: "advanced", picks: { "terminal-settings": false } })
  })

  it("simplifies the composer in Simple, and shows it whole in Advanced until picked", () => {
    expect(featureOn(defaultFeatureSettings, "simplified-composer")).toBe(true)
    expect(featureOn(advanced, "simplified-composer")).toBe(false)
    const picked = applyFeatureChange(advanced, {
      kind: "feature",
      id: "simplified-composer",
      on: true,
    })
    expect(picked.picks).toEqual({ "simplified-composer": true })
    expect(featureOn(picked, "simplified-composer")).toBe(true)
  })

  it("names only the features in its table", () => {
    expect(isAppFeature("terminal-settings")).toBe(true)
    expect(isAppFeature("toString")).toBe(false)
    expect(isAppFeature(1)).toBe(false)
  })
})
