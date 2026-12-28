// @vitest-environment jsdom
import { act, useContext } from "react"
import { createRoot } from "react-dom/client"
import { Provider } from "react-redux"
import { expect, it } from "vitest"
import type { InstalledPlugin } from "@nessa/client/internal"
import { InstalledAppsContext } from "../../installed-apps/ui/installed-apps-context"
import { testStore } from "../../workspace/testing"
import { ProjectsPage } from "./projects-page"

;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true

const app = (pluginId: string, place: "focus" | "pane") =>
  ({
    pluginId,
    packageVersion: "1.0.0",
    setup: { projectId: `app-${pluginId}` },
    views: [{ id: "main", places: [place], opens: "here" }],
    commands: [],
    keepsSessions: true,
  }) as unknown as InstalledPlugin

it.each([
  ["no sidebar row to an app that only stands beside chats", "Phones", false],
  ["a sidebar row to an app with a page", "Notes", true],
])("[COMPANION-005|unit|focus-is-not-a-pane] offers %s", async (_, name, pins) => {
  const listing = {
    kind: "ready" as const,
    apps: [app("phones", "focus"), app("notes", "pane")],
  }
  function Apps() {
    const context = useContext(InstalledAppsContext)
    return (
      <InstalledAppsContext value={{ ...context, listing }}>
        <ProjectsPage />
      </InstalledAppsContext>
    )
  }
  const host = document.createElement("div")
  document.body.append(host)
  const root = createRoot(host)
  await act(async () =>
    root.render(
      <Provider store={testStore()}>
        <Apps />
      </Provider>,
    ),
  )
  const card = [...host.querySelectorAll(".projects-card")].find((each) =>
    each.textContent?.includes(name),
  )
  await act(async () => {
    card?.querySelector("button")?.focus()
    card?.dispatchEvent(new MouseEvent("contextmenu", { bubbles: true }))
  })
  const rows = [...document.querySelectorAll('[role="menuitem"]')]
  expect(rows.map((row) => row.textContent)).toEqual(
    pins
      ? ["Open", "Pin to sidebar", "Project settings…"]
      : ["Open", "Project settings…"],
  )
  await act(async () => root.unmount())
  host.remove()
})
