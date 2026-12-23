// @vitest-environment jsdom
import { act, createElement } from "react"
import { createRoot } from "react-dom/client"
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest"
import { openNessaPage } from "../../../src/composition/page"
import { askForHelp, saveStudySheet, useHost, type Host } from "./host"

const PROJECT = "ch_abcdefgh27"

function openPage() {
  const said: Array<{ readonly id?: string; readonly method: string }> = []
  let hear: (message: unknown) => void = () => {}
  const nessa = openNessaPage({
    port: {
      post: (message) => said.push(message as (typeof said)[number]),
      listen: (handler) => {
        hear = handler
      },
    },
    theme: "light",
    wear: () => {},
    random: (bytes) => crypto.getRandomValues(bytes),
  })
  return {
    nessa,
    said,
    context: (projectId?: string) =>
      hear({
        jsonrpc: "2.0",
        method: "nessa/app-context",
        params: { view: "main", place: "sidebar", projectId },
      }),
    refuse: (code: string) =>
      hear({
        jsonrpc: "2.0",
        id: said.at(-1)?.id,
        error: { code: -32000, message: code, data: { code } },
      }),
  }
}

describe("the student workspace asks Nessa through its page's client (PLUGIN-003)", () => {
  beforeEach(() => {
    vi.stubGlobal("IS_REACT_ACT_ENVIRONMENT", true)
  })
  afterEach(() => {
    vi.unstubAllGlobals()
  })

  function mount(nessa: ReturnType<typeof openPage>["nessa"] | undefined) {
    const seen: Array<Host | undefined> = []
    const root = createRoot(document.createElement("div"))
    const Probe = () => {
      seen.push(useHost(nessa))
      return null
    }
    act(() => root.render(createElement(Probe)))
    return { now: () => seen.at(-1), leave: () => act(() => root.unmount()) }
  }

  it("has a host once the window names the app's own project, and not outside Nessa", () => {
    const page = openPage()
    const mounted = mount(page.nessa)
    expect(page.said).toEqual([{ jsonrpc: "2.0", method: "nessa/ready" }])
    expect(mounted.now()).toBeUndefined()
    act(() => page.context())
    expect(mounted.now()).toBeUndefined()
    act(() => page.context(PROJECT))
    expect(mounted.now()).toEqual({ client: page.nessa.client, projectId: PROJECT })
    mounted.leave()

    const alone = mount(undefined)
    expect(alone.now()).toBeUndefined()
    alone.leave()
  })

  it("asks for help in its own project with an agent lead, and hears a refusal", async () => {
    const { nessa, said, refuse } = openPage()
    const asked = askForHelp(
      { client: nessa.client, projectId: PROJECT },
      "Help with Systems & Algorithms",
    )
    expect(said).toEqual([
      expect.objectContaining({
        method: "nessa/call",
        params: {
          method: "issue.create",
          params: {
            projectId: PROJECT,
            title: "Help with Systems & Algorithms",
            startLead: {},
          },
        },
      }),
    ])
    refuse("forbidden")
    const error = await asked.catch((cause: unknown) => cause)
    expect(nessa.refusal(error)).toBe("forbidden")
  })

  it("saves a study sheet as markdown in its own project (PLUGIN-010)", async () => {
    const { nessa, said, refuse } = openPage()
    const saved = saveStudySheet(
      { client: nessa.client, projectId: PROJECT },
      { name: "CS 220 study sheet.md", content: "# CS 220: study sheet\n" },
      "r-1",
    )
    expect(said).toEqual([
      expect.objectContaining({
        method: "nessa/call",
        params: {
          method: "artifact.save",
          params: {
            projectId: PROJECT,
            requestId: "r-1",
            name: "CS 220 study sheet.md",
            mediaType: "text/markdown",
            content: "# CS 220: study sheet\n",
          },
        },
      }),
    ])
    refuse("quota")
    await expect(saved).rejects.toThrow()
  })
})
