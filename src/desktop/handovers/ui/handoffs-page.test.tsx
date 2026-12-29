// @vitest-environment jsdom
import { act, type ReactNode } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest"
import { selectFocusedSessionId } from "../../workspace/adapters/store/selectors"
import { workspaceActions } from "../../workspace/adapters/store/slice"
import { DEFAULT_CHANNEL_ID } from "../../workspace/model/gateway-id"
import type { HandoverAsks } from "../../workspace/model/handover"
import type { WorkspaceIndex } from "../../workspace/model/workspace-index"
import { settle, testIndex } from "../../workspace/testing"
import { handedWindow } from "../../workspace/ui/handover/testing/handed-window"
import { keyless } from "../../workspace/ui/handover/testing/keyless"
import { useHandoffs } from "../../workspace/ui/handover/use-handoffs"
import HandoffsPage from "./handoffs-page"

let root: Root
let host: HTMLDivElement
beforeEach(() => {
  ;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true
  host = document.createElement("div")
  document.body.append(host)
  root = createRoot(host)
})
afterEach(async () => {
  await act(async () => root.unmount())
  host.remove()
})

const waiting: HandoverAsks = {
  isSignedIn: true,
  trouble: null,
  items: [
    { invitationId: "i1", username: "maya", title: "A chat", bytes: 2048, askedAtMs: 0 },
  ],
}

async function asked(
  index?: WorkspaceIndex,
  channel?: string,
  around: (view: ReactNode) => ReactNode = (view) => view,
) {
  const page = await handedWindow(
    root,
    () => around(<HandoffsPage channel={channel} />),
    index,
  )
  await act(async () => {
    page.store.dispatch(
      workspaceActions.handoverAsksHeard({
        asks: waiting,
      }),
    )
  })
  return page
}

function withoutProjects(): WorkspaceIndex {
  const index = testIndex()
  const [channel] = index.channels
  return {
    ...index,
    channels: [{ ...channel, id: DEFAULT_CHANNEL_ID }],
    sessions: index.sessions.map((each) => ({ ...each, channelId: DEFAULT_CHANNEL_ID })),
  }
}

const button = (name: string) => {
  const found = [...document.querySelectorAll<HTMLElement>("button")].find(
    (each) => each.textContent === name,
  )
  if (!found) throw new Error(`no button ${name}`)
  return found
}

async function openMenu(trigger: HTMLElement | null) {
  await act(async () => {
    trigger?.dispatchEvent(
      new MouseEvent("pointerdown", { bubbles: true, cancelable: true, button: 0 }),
    )
  })
}

async function answer(name: string) {
  await act(async () => button(name).click())
}

async function acceptOutsideProjects() {
  await openMenu(button("Accept"))
  const places = [...document.querySelectorAll<HTMLElement>('[role="menuitem"]')]
  expect(places.length).toBeGreaterThan(1)
  expect(places[0]?.textContent).toBe("No project")
  await act(async () => places[0]?.click())
  await act(() => settle())
}

describe("the Handoffs page", () => {
  it("[HANDOVER-018|test|received-and-sent-in-one-place] asks as it opens, and lists what waits and what was sent, each with its answers", async () => {
    const { look, decline, accept, hear } = await asked()
    expect(look).toHaveBeenCalledTimes(1)
    await hear({ stage: "theirs" })
    const groups = [...document.querySelectorAll("[data-handoffs] section")]
    expect(groups.map((group) => group.getAttribute("aria-label"))).toEqual([
      "Received",
      "Sent",
    ])
    expect(groups[0]?.textContent).toMatch(/A chat.*maya · 2.* KB · 1m ago/u)
    expect(groups[1]?.textContent).toContain("Handed off to alex")
    await acceptOutsideProjects()
    await vi.waitFor(() => expect(accept).toHaveBeenCalledWith("i1", null))
    expect(groups[0]?.textContent).toContain("That agent isn’t set up on this computer.")
    await answer("Decline")
    expect(decline).toHaveBeenCalledWith("i1")
  })

  it("[HANDOVER-018|test|opens-by-itself-once-here] an accepted chat opens by itself once it is here, and not before", async () => {
    const { store, accept, hear } = await asked(withoutProjects())
    const front = () => selectFocusedSessionId(store.getState())
    const before = front()
    expect(before).not.toBe("c")
    accept.mockResolvedValue({ sessionId: "c", stays: null })
    await hear({ sessionId: "c", side: "received", stage: "arriving", username: "maya" })
    await answer("Accept")
    await vi.waitFor(() => expect(accept).toHaveBeenCalled())
    expect(front()).toBe(before)
    expect(document.body.textContent).toContain("Opening…")
    await hear({ sessionId: "c", side: "received", stage: "here", username: "maya" })
    expect(front()).toBe("c")
  })

  it("says so when an accepted chat was taken back before it arrived, and shows the rest", async () => {
    const { store, accept, hear } = await asked(withoutProjects())
    accept.mockResolvedValue({ sessionId: "gone", stays: null })
    await answer("Accept")
    await act(() => settle())
    await hear({
      sessionId: "gone",
      side: "received",
      stage: "arriving",
      username: "maya",
    })
    await act(async () => {
      store.dispatch(workspaceActions.handoversHeard({ handovers: [] }))
    })
    expect(document.body.textContent).toContain(
      "That chat was taken back before it arrived.",
    )
  })
})

describe("the Handoffs of one project", () => {
  function Offered({ channel }: { channel: string | undefined }) {
    const { isShown, waiting } = useHandoffs(channel)
    return <p>{isShown ? `Handoffs ${waiting}` : "nothing"}</p>
  }

  it("[HANDOVER-018|test|quiet-until-something-is-there] a project offers it only while something is handed over or waits, and counts only what waits", async () => {
    const project = testIndex().sessions[0]?.channelId
    const { store, hear } = await handedWindow(root, () => <Offered channel={project} />)
    expect(host.textContent).toBe("nothing")
    await hear({ stage: "asked" })
    expect(host.textContent).toBe("Handoffs 0")
    await hear({ side: "received", stage: "here" })
    expect(host.textContent).toBe("nothing")
    await act(async () => {
      store.dispatch(workspaceActions.handoverAsksHeard({ asks: waiting }))
    })
    expect(host.textContent).toBe("Handoffs 1")
  })

  it("[HANDOVER-018|test|each-project-lists-its-own] lists its own chats and accepts into it without asking where", async () => {
    const index = testIndex()
    const [mine] = index.sessions
    const theirs = index.channels.find(({ id }) => id !== mine?.channelId)
    const project = mine?.channelId
    const { accept, hear } = await handedWindow(root, () => (
      <HandoffsPage channel={project} />
    ))
    await hear({ stage: "theirs" })
    expect(document.body.textContent).toContain("Handed off to alex")
    await act(async () => root.render(null))
    const other = await handedWindow(root, () => (
      <HandoffsPage channel={theirs?.id ?? "another"} />
    ))
    await other.hear({ stage: "theirs" })
    expect(document.body.textContent).not.toContain("Handed off to alex")
    expect(accept).not.toHaveBeenCalled()
  })

  it("a project of another computer can’t take the chat, so it asks where", async () => {
    const { accept } = await asked(undefined, "somewhere-else")
    await acceptOutsideProjects()
    await vi.waitFor(() => expect(accept).toHaveBeenCalledWith("i1", null))
  })

  it("an accepted chat goes to the project whose tab it is", async () => {
    const project = testIndex().sessions[0]?.channelId
    const { accept } = await asked(undefined, project)
    await answer("Accept")
    await vi.waitFor(() => expect(accept).toHaveBeenCalledWith("i1", project))
  })

  it("[HANDOVER-020|test|accepting-opens-the-key] makes the account key first when there is none, and then accepts into the chosen project", async () => {
    const project = testIndex().sessions[0]?.channelId
    const { accountKey, around } = keyless({ hasRecoveryCode: true })
    const { accept } = await asked(undefined, project, around)
    const kinds: string[] = []
    accept.mockImplementation(async () => {
      kinds.push((await accountKey.standing()).kind)
      return { sessionId: null, stays: "That agent isn’t set up on this computer" }
    })
    await answer("Accept")
    const understands = () =>
      [...document.querySelectorAll("button")].find(
        (each) => each.textContent === "I understand",
      )
    await vi.waitFor(() => expect(understands()).toBeDefined())
    await act(async () => understands()?.click())
    await vi.waitFor(() => expect(accept.mock.calls).toEqual([["i1", project]]))
    expect(kinds).toEqual(["open"])
  })

  it("the keyboard stays on Accept while it waits and once it is answered", async () => {
    const { accept } = await asked(undefined, testIndex().sessions[0]?.channelId)
    let refuse = () => {}
    accept.mockImplementationOnce(
      () => new Promise((_, no) => (refuse = () => no(new Error("no answer")))),
    )
    button("Accept").focus()
    await answer("Accept")
    expect(button("Accept").getAttribute("aria-disabled")).toBe("true")
    await vi.waitFor(() => expect(document.activeElement).toBe(button("Accept")))
    await answer("Accept")
    expect(document.querySelector('[role="menu"]')).toBeNull()
    expect(accept).toHaveBeenCalledTimes(1)
    await act(async () => refuse())
    await vi.waitFor(() =>
      expect(button("Accept").getAttribute("aria-disabled")).toBe("false"),
    )
    expect(document.activeElement).toBe(button("Accept"))
  })

  it("the keyboard moves to the title once an accepted chat leaves its button", async () => {
    const { store, accept } = await asked(undefined, testIndex().sessions[0]?.channelId)
    accept.mockResolvedValueOnce({ sessionId: "s-new", stays: null })
    button("Accept").focus()
    await answer("Accept")
    await vi.waitFor(() => expect(document.activeElement).toBe(button("Accept")))
    await act(async () => {
      store.dispatch(
        workspaceActions.handoversHeard({
          handovers: [
            {
              sessionId: "s-new",
              side: "received",
              stage: "arriving",
              username: "maya",
              trouble: null,
              told: null,
            },
          ],
        }),
      )
      store.dispatch(
        workspaceActions.handoverAsksHeard({ asks: { ...waiting, items: [] } }),
      )
    })
    await vi.waitFor(() => expect(document.activeElement?.textContent).toBe("Handoffs"))
  })
})
