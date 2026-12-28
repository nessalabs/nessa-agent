// @vitest-environment jsdom
import { act, createElement } from "react"
import { createRoot } from "react-dom/client"
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest"
import type { ArtifactsCreateResult, Issue } from "@nessa/client"
import { openNessaPage } from "../../../src/entrances/page-client"
import { askForHelp, saveStudySheet, useHost, type Host } from "./host"

const PROJECT = "ch_abcdefgh27"

const issue: Issue = {
  issueId: `iss_${"0".repeat(32)}`,
  number: 4,
  projectId: PROJECT,
  title: "Help with Systems & Algorithms",
  description: "",
  status: "todo",
  priority: "none",
  labels: [],
  external: [],
  createdBy: { kind: "plugin", id: "student-workspace", person: "p-1" },
  createdAtMs: 1,
  updatedAtMs: 1,
  revision: 1,
  changeSeq: 1,
  helpers: [],
  childCount: 0,
  doneChildren: 0,
  entryCount: 1,
  lastEntryAtMs: 1,
}

const sheet: ArtifactsCreateResult = {
  requestId: "r-1",
  sessionId: "0b7f0f0e-3c3e-4b8e-9d5a-3f1f0a1b2c3d",
  artifactId: "0".repeat(32),
  version: 1,
}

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
    answer: (result: unknown) => hear({ jsonrpc: "2.0", id: said.at(-1)?.id, result }),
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
    const { nessa, said, answer, refuse } = openPage()
    const host = { client: nessa.client, projectId: PROJECT }
    const asked = askForHelp(host, issue.title)
    expect(said).toEqual([
      expect.objectContaining({
        method: "nessa/call",
        params: {
          method: "issues.create",
          params: {
            requestId: expect.any(String),
            projectId: PROJECT,
            title: "Help with Systems & Algorithms",
            startLead: {},
          },
          atLeastMs: 368_000,
        },
      }),
    ])
    answer({ issue })
    await expect(asked).resolves.toEqual({ issue })

    const again = askForHelp(host, issue.title)
    refuse("not_allowed")
    const error = await again.catch((cause: unknown) => cause)
    expect(nessa.refusal(error)).toBe("not_allowed")
  })

  it("saves a study sheet as markdown in its own project (PLUGIN-010)", async () => {
    const { nessa, said, answer, refuse } = openPage()
    const save = () =>
      saveStudySheet(
        { client: nessa.client, projectId: PROJECT },
        { name: "CS 220 study sheet.md", content: "# CS 220: study sheet\n" },
        "r-1",
      )
    const saved = save()
    expect(said).toEqual([
      expect.objectContaining({
        method: "nessa/call",
        params: {
          atLeastMs: expect.any(Number),
          method: "artifacts.create",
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
    answer(sheet)
    await expect(saved).resolves.toEqual(sheet)

    const again = save()
    refuse("quota")
    const error = await again.catch((cause: unknown) => cause)
    expect(nessa.refusal(error)).toBe("quota")
  })
})
