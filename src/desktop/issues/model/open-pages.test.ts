import { describe, expect, it } from "vitest"
import { qualifyEntityId } from "../../workspace/model/gateway-id"
import { generalSpaceOf } from "./general-tabs"
import { tabsOpenInProjects, type TabPlaces } from "./open-pages"
import type { ProjectTabs } from "./project-tabs"
import { appSpaceOf } from "./space"

const site = "ch_aaaaaaaaaa"
const page = (id: string, url: string, more: object = {}) =>
  ({ kind: "browser", id, url, title: null, ...more }) as const
const tabs = (...tabs: ProjectTabs["tabs"]): ProjectTabs => ({ tabs, front: "lead" })
const places = (some: Partial<TabPlaces>): TabPlaces => ({
  projects: {},
  parking: { parked: [], front: null },
  appProjects: [],
  ...some,
})

describe("the pages open in projects", () => {
  it("[BROWSERPAGES-005|test|open-and-parked] names every page a project has open, in a pane too", () => {
    const found = tabsOpenInProjects(
      places({
        projects: {
          [site]: tabs(page("web:1", "https://a.com/", { title: "A" }), {
            kind: "tasks",
            id: "tasks",
            page: null,
          }),
          [appSpaceOf("notes")]: tabs(page("web:3", "https://c.com/")),
        },
        parking: {
          parked: [
            { key: `${site}/web:2`, project: site, tab: page("web:2", "https://b.com/") },
          ],
          front: null,
        },
        appProjects: [{ appId: "notes", project: "ch_bbbbbbbbbb", keepsChats: true }],
      }),
    )
    expect(found.map(({ project, url, title }) => [project, url, title])).toEqual([
      [site, "https://a.com/", "A"],
      ["ch_bbbbbbbbbb", "https://c.com/", ""],
      [site, "https://b.com/", ""],
    ])
  })

  it("[BROWSERPAGES-005|test|never-told] leaves out private pages, empty ones, those of no project and another gateway's", () => {
    const remote = qualifyEntityId("team", site)
    const found = tabsOpenInProjects(
      places({
        projects: {
          [site]: tabs(
            page("web:1", "https://secret.com/", { private: true }),
            page("web:2", ""),
          ),
          [generalSpaceOf("1")]: tabs(page("web:3", "https://loose.com/")),
          [remote]: tabs(page("web:4", "https://team.com/")),
        },
      }),
    )
    expect(found).toEqual([])
  })
})
