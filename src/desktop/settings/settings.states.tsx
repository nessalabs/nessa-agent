import { matrix, type Feature } from "@nessalabs/lightbox"
import { advancedMode, desktop, openSettings } from "../lightbox/window"
import { appFeatures } from "../app-mode/model/app-mode"
import { categoryFeature, settingsCategories } from "./model/settings-catalogue"

const needsAdvanced = (category: Place["category"]) => {
  const feature = categoryFeature(category.id)
  return (
    feature !== undefined &&
    appFeatures.some((each) => each.id === feature && each.advanced)
  )
}

export default {
  title: "Settings/Sections",
  about: "Every Settings page, opened from the window with ⌘, as a person does.",
  widths: [1280],
} satisfies Feature

type Place = { category: (typeof settingsCategories)[number]; tab: { label: string } }

const pages: Record<string, Place> = Object.fromEntries(
  settingsCategories.flatMap((category) =>
    category.tabs.map(
      (tab) => [`${category.label} › ${tab.label}`, { category, tab }] as const,
    ),
  ),
)

export const EveryPage = matrix({ page: Object.keys(pages) }, desktop(), {
  play: async (context, cell) => {
    const { category, tab } = pages[cell.page]
    if (needsAdvanced(category)) await advancedMode(context)
    await openSettings(context, category.label, tab.label)
  },
})
