// @vitest-environment jsdom
import type { PublishAsk } from "../../../../conversation"
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { Provider } from "react-redux"
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest"
import { shareWindow, type ShareWindow } from "../../../publish/testing/share-window"
import { ShareBoxHost } from "../../../publish"
import { loadWorkspace, openSession } from "../../adapters/store/commands"
import { workspaceActions } from "../../adapters/store/slice"
import { emptyTranscript, type Approval } from "../../model/transcript"
import { fakeSource, settle, testStore } from "../../testing"
import { tripArtifacts } from "../../sample"
import { PublishAskCard } from "./publish-ask-card"

const sessionId = "b"
const first: PublishAsk = {
  artifactId: tripArtifacts.trip,
  version: 3,
  title: "Trip planner",
  kind: "app",
  access: "public",
  together: true,
  url: "https://trip-planner-sam.nessa.page",
}
const asked = (publish: PublishAsk, more: Partial<Approval> = {}): Approval => ({
  id: "review-1",
  command: "publish_page",
  reason: "",
  origin: { kind: "app", server: "nessa-agents", tool: "publish_page" },
  options: [
    { id: "deny", label: "Deny", choice: "deny" },
    { id: "once", label: "Allow once", choice: "once" },
  ],
  ask: "tool",
  publish,
  ...more,
})

let host: HTMLDivElement
let root: Root
let cloud: ShareWindow
beforeEach(async () => {
  cloud = shareWindow("publish-agent")
  await cloud.show(<ShareBoxHost />)
  host = document.createElement("div")
  document.body.append(host)
  root = createRoot(host)
})
afterEach(async () => {
  await act(async () => root.unmount())
  host.remove()
  await cloud.close()
})

async function shown(approval: Approval, refuseAnswer = false) {
  const source = fakeSource()
  const transcript = {
    ...emptyTranscript(sessionId),
    revision: 1,
    approvals: [approval],
  }
  source.transcripts.set(sessionId, transcript)
  if (refuseAnswer) source.deny = () => Promise.reject(new Error("offline"))
  const store = testStore(source)
  await store.dispatch(loadWorkspace())
  store.dispatch(openSession({ sessionId }))
  store.dispatch(workspaceActions.transcriptLoaded({ transcript }))
  await settle()
  await act(async () =>
    root.render(
      <Provider store={store}>
        {approval.publish ? (
          <PublishAskCard
            sessionId={sessionId}
            approval={approval}
            ask={approval.publish}
          />
        ) : null}
      </Provider>,
    ),
  )
  return () => source.calls.filter(([name]) => name === "approve" || name === "deny")
}

const button = (name: string) => {
  const found = [...host.querySelectorAll("button")].find(
    (each) => each.textContent === name,
  )
  if (!found) throw new Error(`No button ${name}`)
  return found
}
const press = (name: string) =>
  act(async () => {
    button(name).click()
    await settle(20)
  })

describe("an agent's question before it publishes", () => {
  it("[PAGEUI-009|test|ask-card] says what, where and for whom, and sends nothing by itself", async () => {
    const answers = await shown(asked(first))
    expect(host.textContent).toContain("Publish Trip planner?")
    expect(host.textContent).toContain("trip-planner-sam.nessa.page")
    expect(host.textContent).toContain("Anyone can open it")
    expect(answers()).toEqual([])
  })

  it("[PAGEUI-009|test|ask-card] takes no answer before the question is read whole", async () => {
    await shown(asked(first, { loading: "reading" }))
    expect(button("Publish").disabled).toBe(true)
    expect(button("Not now").disabled).toBe(true)
  })

  it("[PAGEUI-009|test|ask-update] names the version an update would bring out, and keeps its reach", async () => {
    await shown(
      asked({ ...first, kind: "doc", access: "private", pageId: "page-1", version: 4 }),
    )
    expect(host.textContent).toContain("Update Trip planner?")
    expect(host.textContent).toContain("Version 4 goes live. Only people you add can")
    expect(host.textContent).toContain("They see later changes as they’re made.")
    expect(button("Update").disabled).toBe(false)
  })

  it("[PAGEUI-009|test|ask-update] says that a page taken down goes back up, and what the agent changed", async () => {
    await shown(
      asked({
        ...first,
        pageId: "page-1",
        version: 4,
        takenDown: true,
        note: "Added a packing list",
      }),
    )
    expect(host.textContent).toContain(
      "The page is down now. Version 4 puts it back up. Anyone can",
    )
    expect(host.textContent).toContain("What changed: Added a packing list")
  })

  it("[PAGEUI-009|test|ask-answers] allows this one request on Publish", async () => {
    const answers = await shown(asked(first))
    await press("Publish")
    expect(answers()).toEqual([
      ["approve", sessionId, "review-1", "once", "person", "once"],
    ])
  })

  it("[PAGEUI-009|test|ask-answers] refuses it on Not now", async () => {
    const answers = await shown(asked(first))
    await press("Not now")
    expect(answers()).toEqual([["deny", sessionId, "review-1", "person", "deny"]])
    expect(cloud.sent).toEqual([])
  })

  it("[PAGEUI-009|test|ask-change] refuses the request and opens the Share box on Change", async () => {
    const answers = await shown(asked(first))
    await press("Change…")
    expect(answers()).toEqual([["deny", sessionId, "review-1", "person", "deny"]])
    expect(document.body.textContent).toContain("Publish Trip planner")
    await vi.waitFor(
      async () => {
        await act(async () => settle(20))
        expect(document.querySelector('[aria-label="Address"]')).not.toBeNull()
      },
      { timeout: 5_000 },
    )
    expect(cloud.sent).toEqual([])
  })

  it("[PAGEUI-009|test|ask-card] says when the question could not be read, and reads it again", async () => {
    await shown(asked(first, { loading: "failed" }))
    expect(host.textContent).toContain("Couldn’t load this review")
    expect(host.textContent).not.toContain("Anyone")
    expect(button("Try again").disabled).toBe(false)
  })

  it("[PAGEUI-009|test|ask-change] opens no box while the request is still standing", async () => {
    await shown(asked(first), true)
    await press("Change…")
    expect(document.querySelector('[aria-label="Address"]')).toBeNull()
    expect(host.textContent).toContain("Publish Trip planner?")
  })
})
