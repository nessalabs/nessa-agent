import { expect, it } from "vitest"
import { sampleInstalledApps } from "./sample-installed-apps"

it("[PLUGIN-018|test|add-through-setup-sheet] answers an update with the app whose package it was handed", async () => {
  const apps = sampleInstalledApps({ installed: ["student-workspace", "lab-notes"] })
  for (const appId of ["student-workspace", "lab-notes"]) {
    const { package: pkg } = await apps.read(appId)
    const updated = await apps.update(pkg, "r")
    expect(updated.review.pluginId).toBe(appId)
    expect(updated.kind === "updated" && updated.app.pluginId).toBe(appId)
  }
})
