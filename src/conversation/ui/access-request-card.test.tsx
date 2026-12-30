// @vitest-environment jsdom
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeEach, expect, it } from "vitest"
import type { AnswerOutcome, RaiseOutcome } from "../model/access-approval"
import { AccessApprovalsProvider, createChatApprovals } from "./access-approvals"
import { AccessRequestHost } from "./access-request-card"

;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true

let container: HTMLDivElement
let root: Root

beforeEach(() => {
  container = document.createElement("div")
  document.body.append(container)
  const raw = createRoot(container)
  const approvals = createChatApprovals()
  root = {
    render(node) {
      raw.render(
        <AccessApprovalsProvider approvals={approvals}>{node}</AccessApprovalsProvider>,
      )
    },
    unmount() {
      raw.unmount()
    },
  }
})

afterEach(() => {
  act(() => root.unmount())
  container.remove()
})

const access = {
  askId: "fedcba9876543210fedcba9876543210",
  question: "Allow full access in this chat?",
  choices: [
    { label: "Approve", consequence: "Raises this chat to Full access." },
    { label: "Not now", consequence: "Keeps this chat's access as it is." },
  ],
  recommended: 1,
  reason: "The toolchain installs outside the project.",
  access: {
    mode: "full" as "auto" | "full",
    grants: [
      "Agents in this chat can run any command",
      "They won't ask you before they act",
      "You can undo this from Access, under the message box",
    ],
  },
}
const question = {
  askId: "0123456789abcdef0123456789abcdef",
  question: "Ship it today?",
  choices: [
    { label: "Ship", consequence: "It goes out today." },
    { label: "Wait", consequence: "It waits for Monday." },
  ],
  recommended: 0,
  reason: "Every check passed.",
}

type Mode = "ask" | "auto" | "full"
type Shown = typeof access | typeof question | undefined

function host(raised: RaiseOutcome = "taken") {
  const sent: string[] = []
  const raises: Mode[] = []
  let answered: (outcome: AnswerOutcome) => void = () => {}
  const draw = ({
    ask,
    runsAt,
    underway,
    working = false,
    revision = 1,
  }: {
    ask: Shown
    runsAt: Mode | undefined
    underway?: Mode
    working?: boolean
    revision?: number
  }) =>
    act(() =>
      root.render(
        <AccessRequestHost
          chat="c"
          ask={ask}
          runsAt={runsAt}
          underway={underway}
          working={working}
          revision={revision}
          raise={async (mode) => {
            raises.push(mode)
            if (raised === "pending")
              await draw({
                ask,
                runsAt: "ask",
                underway: mode,
                working: true,
                revision: 2,
              })
            return raised
          }}
          answer={(askId, text) => {
            expect(askId).toBe(ask?.askId)
            sent.push(text)
            return new Promise((resolve) => (answered = resolve))
          }}
        />,
      ),
    )
  return {
    sent,
    raises,
    draw,
    answer: (outcome: AnswerOutcome) => act(async () => answered(outcome)),
  }
}

const card = () => container.querySelector<HTMLElement>("[data-access-request]")
const button = (name: string): HTMLButtonElement => {
  const found = [...container.querySelectorAll<HTMLButtonElement>("button")].find(
    (each) => each.textContent === name,
  )
  if (!found) throw new Error(`no button ${name}`)
  return found
}

async function approved() {
  const round = host()
  round.draw({ ask: access, runsAt: "ask" })
  await act(async () => button("Approve").click())
  round.draw({ ask: access, runsAt: "full", revision: 2 })
  await round.answer("sent")
  return round
}

it("keeps the card through the answer, even as the list lets the ask go", async () => {
  const { sent, draw, answer } = host()
  draw({ ask: access, runsAt: "ask" })
  await act(async () => button("Approve").click())
  draw({ ask: access, runsAt: "full", revision: 2 })
  expect(sent).toEqual(["Approve"])
  const drawn = card()
  draw({ ask: undefined, runsAt: "full", revision: 3 })
  expect(card()).toBe(drawn)
  await answer("sent")
  expect(card()).toBe(drawn)
  expect(card()?.dataset.state).toBe("approved")
})

it("sends nothing when the ask leaves in the same look the access arrives", async () => {
  const { sent, draw } = host()
  draw({ ask: access, runsAt: "ask" })
  await act(async () => button("Approve").click())
  draw({ ask: undefined, runsAt: "full", revision: 2 })
  expect(sent).toEqual([])
  expect(card()).toBeNull()
  const again = host()
  again.draw({ ask: access, runsAt: "ask" })
  await act(async () => button("Approve").click())
  again.draw({ ask: question, runsAt: "full", revision: 2 })
  expect(again.sent).toEqual([])
})

it("lets the approved card go for good when another ask comes", async () => {
  const { draw } = await approved()
  draw({ ask: undefined, runsAt: "full", revision: 3 })
  expect(card()?.dataset.state).toBe("approved")
  draw({ ask: question, runsAt: "full", revision: 4 })
  expect(card()).toBeNull()
  draw({ ask: undefined, runsAt: "full", revision: 5 })
  expect(card()).toBeNull()
})

it("lets the approved card go for good when the access is lowered, raised or not again", async () => {
  const { draw } = await approved()
  draw({ ask: undefined, runsAt: "ask", revision: 3 })
  expect(card()).toBeNull()
  draw({ ask: undefined, runsAt: "full", revision: 4 })
  expect(card()).toBeNull()
})

it("waits through an old view, then ends when a newer one settles elsewhere", async () => {
  const { sent, draw } = host()
  draw({ ask: access, runsAt: "ask", revision: 7 })
  await act(async () => button("Approve").click())
  draw({ ask: access, runsAt: "ask", revision: 7 })
  expect(card()?.dataset.state).toBe("approving")
  expect(container.textContent).toContain("Waiting for the access to change.")
  draw({ ask: access, runsAt: "auto", revision: 8 })
  expect(card()?.dataset.state).toBe("asking")
  expect(container.textContent).toContain("Access didn’t change to this.")
  expect(sent).toEqual([])
})

it("waits for the turn's end, and ends when the change on its way is to another access", async () => {
  const { sent, draw } = host("pending")
  draw({ ask: access, runsAt: "ask" })
  await act(async () => button("Approve").click())
  draw({ ask: access, runsAt: "ask", underway: "full", working: true, revision: 2 })
  expect(card()?.dataset.state).toBe("approving")
  expect(container.textContent).toContain("Access changes when the agent stops.")
  expect(container.textContent).not.toContain("You can approve")
  draw({ ask: access, runsAt: "ask", underway: "auto", working: true, revision: 3 })
  expect(card()?.dataset.state).toBe("asking")
  expect(container.textContent).toContain("Access didn’t change to this.")
  expect(sent).toEqual([])
})

it("says a change the running turn already took, and that the answer waits for its end", async () => {
  const { sent, draw } = host("taken")
  draw({ ask: access, runsAt: "ask" })
  await act(async () => button("Approve").click())
  draw({ ask: access, runsAt: "full", working: true, revision: 2 })
  expect(card()?.dataset.state).toBe("approving")
  expect(container.textContent).toContain(
    "Access changed. Your answer goes when the agent stops.",
  )
  expect(sent).toEqual([])
})

it("says another change is on its way, rather than a refusal", async () => {
  const { draw } = host("changing")
  draw({ ask: access, runsAt: "ask" })
  await act(async () => button("Approve").click())
  expect(container.textContent).toContain("Another change to this chat is on its way.")
})

it("sends Not now as the answer, and changes nothing", async () => {
  const { sent, draw, answer } = host()
  draw({ ask: access, runsAt: "ask" })
  await act(async () => button("Not now").click())
  expect(sent).toEqual(["Not now"])
  await answer("failed")
  expect(container.textContent).toContain("Not now was not sent.")
  expect(card()?.dataset.state).toBe("asking")
})

it("sends when the view shows the access before the raise returns, as the panel's does", async () => {
  const sent: string[] = []
  const draw = (runsAt: Mode, revision: number, raise: () => Promise<RaiseOutcome>) =>
    act(() =>
      root.render(
        <AccessRequestHost
          chat="c"
          ask={access}
          runsAt={runsAt}
          underway={undefined}
          working={false}
          revision={revision}
          raise={raise}
          answer={(askId, text) => {
            expect(askId).toBe(access.askId)
            sent.push(text)
            return Promise.resolve("sent")
          }}
        />,
      ),
    )
  const raise = async () => {
    await draw("full", 2, raise)
    return "taken" as const
  }
  draw("ask", 1, raise)
  await act(async () => button("Approve").click())
  expect(sent).toEqual(["Approve"])
  expect(card()?.dataset.state).toBe("approved")
})

it("keeps a waiting Approve when the card leaves the screen and comes back", async () => {
  const { sent, draw } = host("pending")
  draw({ ask: access, runsAt: "ask" })
  await act(async () => button("Approve").click())
  draw({ ask: access, runsAt: "ask", underway: "full", working: true, revision: 2 })
  act(() => root.render(<></>))
  draw({ ask: access, runsAt: "full", revision: 3 })
  expect(sent).toEqual(["Approve"])
})

it("sends no command when the chat already runs at the access or more", async () => {
  const { sent, raises, draw } = host()
  draw({ ask: { ...access, access: { ...access.access, mode: "auto" } }, runsAt: "full" })
  await act(async () => button("Approve").click())
  expect(raises).toEqual([])
  expect(sent).toEqual(["Approve"])
})
