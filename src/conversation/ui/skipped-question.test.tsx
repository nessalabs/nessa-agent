// @vitest-environment jsdom
import * as React from "react"
import { createRoot } from "react-dom/client"
import { expect, it } from "vitest"
import { conversation, type Conversation } from "../model"
import { SkippedQuestion } from "./skipped-question"

it("[PANELASK-010|test|asks-again-as-the-person] says the question from the call it was about, and sends the words that ask for it again", async () => {
  const container = document.createElement("div")
  const root = createRoot(container)
  const sent: string[] = []
  const tool = { title: "", kind: "execute", status: "failed", details: "" }
  const remote = {
    permissions: [],
    reviewsWaiting: [],
    questions: [],
    questionsWaiting: [],
    tools: [
      { ...tool, turnId: "older", toolId: "call", input: '{"command":"rm -rf /"}' },
      { ...tool, turnId: "turn", toolId: "call", input: '{"command":"git push"}' },
    ],
  } as unknown as NonNullable<Conversation["remote"]>
  const skipped = { toolId: "call", toolName: "Bash" }
  const show = (
    change: Partial<NonNullable<Conversation["remote"]>>,
    more: Partial<React.ComponentProps<typeof SkippedQuestion>> = {},
  ) =>
    React.act(async () =>
      root.render(
        <SkippedQuestion
          skipped={skipped}
          turnId="turn"
          conversation={{ ...conversation("tab"), remote: { ...remote, ...change } }}
          missed={[skipped]}
          ownerAsked={false}
          reachable
          agentName="Claude"
          onAskAgain={(words) => sent.push(words)}
          {...more}
        />,
      ),
    )
  await show({})
  expect(container.textContent).toBe("Not answered: git push·Ask again")
  await React.act(async () => container.querySelector("button")?.click())
  expect(sent).toEqual([
    "I missed this question: Run this command? git push\nPlease ask me again.",
  ])
  await show({ reviewsWaiting: [{ reviewId: "r", toolName: "Bash", failed: false }] })
  expect(container.querySelector("button")).toBeNull()
  await show({}, { ownerAsked: true })
  expect(container.querySelector("button")).toBeNull()
  await show({}, { missed: undefined })
  expect(container.querySelector("button")).toBeNull()
  await React.act(async () => root.unmount())
})
