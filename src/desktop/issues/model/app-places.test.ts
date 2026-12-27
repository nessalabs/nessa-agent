import { expect, it } from "vitest"
import { appProjectsOf, listedApps, ownProjects, placesEnded } from "./app-places"

it("[SPACE-006|unit] an installed app names its project once it has one", () => {
  expect(
    appProjectsOf([
      { pluginId: "workflows", keepsSessions: true, setup: { projectId: "one" } },
      { pluginId: "board", setup: { projectId: "two" } },
      { pluginId: "starting", keepsSessions: true, setup: {} },
      { pluginId: "local" },
    ]),
  ).toEqual([
    { appId: "workflows", project: "one", keepsChats: true },
    { appId: "board", project: "two", keepsChats: false },
  ])
})

it("[SPACE-006|unit] lists an app's project as a project only when its chats show nowhere else", () => {
  const projects = ["mine", "flows", "board", "old"].map((id) => ({ id }))
  const apps = [
    { appId: "workflows", project: "flows", keepsChats: true },
    { appId: "board", project: "board", keepsChats: false },
    { appId: "notes", project: "old", keepsChats: false },
  ]
  const sessions = { a: { channelId: "flows" }, b: { channelId: "old" } }
  expect(ownProjects(projects, apps, sessions).map(({ id }) => id)).toEqual([
    "mine",
    "old",
  ])
  expect(ownProjects(projects, [], sessions)).toBe(projects)
})

it("[SPACE-006|unit] keeps the shown place of an app that is not pinned", () => {
  const apps = [{ pluginId: "workflows" }]
  const held = (shown: boolean) => [{ appId: "workflows", tabs: 0, shown }]
  expect(listedApps(apps, held(true))).toEqual(apps)
  expect(placesEnded(apps, held(true))).toEqual([])
  expect(listedApps(apps, held(false))).toEqual([])
  expect(placesEnded(apps, held(false))).toEqual(["workflows"])
})
