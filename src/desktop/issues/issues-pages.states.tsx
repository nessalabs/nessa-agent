import { flow, matrix, type Feature, type PlayContext } from "@nessalabs/lightbox"
import { desktop, keyFor, pickLayout } from "../lightbox/window"
import { workspaceLayouts } from "../model/workspace-layout"

export default {
  title: "Issues/Pages and tabs",
  about:
    "Every page and project tab of the Issues layout: Library, Projects, New tab, a project's chat, its settings and menus.",
  widths: [1280],
} satisfies Feature

type Play = (context: PlayContext) => Promise<void>

const layout = workspaceLayouts.find((each) => each.id === "issues")?.label ?? "Issues"

const then =
  (...labels: readonly (string | RegExp)[]): Play =>
  async ({ press }) => {
    for (const label of labels) await press(label)
  }

const project = /^desktop-app/

const pages: Record<string, Play> = {
  "Library recents": then(/^Library/),
  "Library artifacts": async ({ press, click }) => {
    await press(/^Library/)
    await click({ text: /^\s*Artifacts/, among: '.library-tabs [role="tab"]' })
  },
  "Library projects": async ({ press, click }) => {
    await press(/^Library/)
    await click({ text: /^\s*Projects/, among: '.library-tabs [role="tab"]' })
  },
  "Library list": async ({ press, click }) => {
    await press(/^Library/)
    await click('[role="radio"][aria-label="List"]')
  },
  "Library type filter": async ({ press, click }) => {
    await press(/^Library/)
    await click("[data-library-filters]")
    await click('[data-library-filter="type"]')
  },
  "Artifact opened": then(/^Library/, /^Open Pane layout/),
  Projects: then("Projects"),
  Decisions: then(/^Decisions/),
  "Student workspace": then(/^Student workspace/),
  "Quick switcher": async ({ key, press, find }) => {
    await press(project)
    await find(".project-page")
    await key(keyFor("switcher"))
    await find(".workspace-switcher")
  },
}

const tabs: Record<string, Play> = {
  "New tab": then(/^New tab/),
  Chats: then(/^New tab/, /^Chats/),
  Browser: then(/^New tab/, /^Browser/),
  "Project chat": then(project),
  "Add menu": then(project, "Add"),
  "Chat details": then(project, /^Chat details/),
  "Pane actions": then(project, "Pane actions"),
  "Composer more": then(project, "More"),
}

const play =
  (views: Record<string, Play>, id: string): Play =>
  async (context) => {
    await pickLayout(context, layout)
    await views[id]?.(context)
  }

export const Pages = matrix({ page: Object.keys(pages) }, desktop(), {
  play: (context, { page }) => play(pages, page)(context),
})

export const Tabs = matrix({ tab: Object.keys(tabs) }, desktop(), {
  play: (context, { tab }) => play(tabs, tab)(context),
})

export const ProjectMenu = flow(desktop(), {
  "Issues layout": (context) => pickLayout(context, layout),
  "Project menu": async ({ find }) => {
    const row = await find({
      text: project,
      among: ".issues-side button, .issues-side a",
    })
    const { left, top } = row.getBoundingClientRect()
    row.dispatchEvent(
      new MouseEvent("contextmenu", {
        bubbles: true,
        cancelable: true,
        button: 2,
        clientX: left + 40,
        clientY: top + 12,
      }),
    )
  },
  "Project settings": ({ press }) => press(/^Project settings/),
})
