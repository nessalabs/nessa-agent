// @vitest-environment jsdom
import { act, type ReactNode } from "react"
import { createRoot, type Root } from "react-dom/client"
import { Provider } from "react-redux"
import { afterEach, beforeAll, beforeEach, expect, it, vi } from "vitest"
import { preloadReplyMarkdown } from "@nessa-ui/react/reply-markdown"
import { ClockProvider } from "../../../../clock"
import { GithubMarkdown } from "../../../github-issues/ui/github-activity"
import { IssueMarkdown } from "../../../issues/ui/issue-markdown"
import { mergeArtifact } from "../../model/artifact-merge"
import { fakeSource, testIndex, testStore } from "../../testing"
import { ArtifactMerge } from "../artifacts/artifact-merge-view"
import { DecisionDoc } from "../decisions/decision-doc"
import { AgentProse } from "./rich-text"

const picture = "https://evil.example/p.gif?d=SECRET"
const said = `![Plan](${picture}) and [the site](https://named.example/a)`

let host: HTMLDivElement
let root: Root

beforeAll(() => preloadReplyMarkdown())

beforeEach(() => {
  vi.stubGlobal("IS_REACT_ACT_ENVIRONMENT", true)
  host = document.createElement("div")
  document.body.append(host)
  root = createRoot(host)
})

afterEach(async () => {
  await act(async () => root.unmount())
  host.remove()
  vi.unstubAllGlobals()
})

const decision = {
  title: "Chat",
  askedAtMs: 0,
  sessionId: "a",
  channelId: "desktop",
  ask: {
    askId: "ask",
    kind: "choice",
    question: "Which?",
    background: said,
    choices: [{ label: "One", consequence: "Then.", detail: said }],
  },
} as unknown as Parameters<typeof DecisionDoc>[0]["decision"]

const hosts: Record<string, { images: number; node: () => ReactNode }> = {
  "a chat reply": { images: 1, node: () => <AgentProse text={said} /> },
  "a task": {
    images: 1,
    node: () => <IssueMarkdown project="desktop">{said}</IssueMarkdown>,
  },
  "a GitHub comment": { images: 1, node: () => <GithubMarkdown body={said} /> },
  "an artifact's merge": {
    images: 2,
    node: () => (
      <ArtifactMerge
        merge={mergeArtifact("Old", `Mine ${said}`, `Theirs ${said}`, [])}
        agent="Codex"
        onSettle={() => {}}
      />
    ),
  },
  "a decision": {
    images: 2,
    node: () => <DecisionDoc decision={decision} picked={[]} fromCall={undefined} />,
  },
}

it.each(Object.entries(hosts))(
  "CHATIMG-005: %s asks no host its text names until the image is pressed",
  async (_name, { images, node }) => {
    await act(async () =>
      root.render(
        <Provider store={testStore(fakeSource(testIndex()))}>
          <ClockProvider now={() => 0} elapsed={() => 0}>
            {node()}
          </ClockProvider>
        </Provider>,
      ),
    )
    expect(host.textContent).toContain("the site")
    expect(host.querySelectorAll("img")).toHaveLength(0)
    const controls = host.querySelectorAll<HTMLButtonElement>("[data-remote-image]")
    expect(controls).toHaveLength(images)
    await act(async () => controls[0]?.click())
    expect([...host.querySelectorAll("img")].map((image) => image.src)).toEqual([picture])
  },
)
