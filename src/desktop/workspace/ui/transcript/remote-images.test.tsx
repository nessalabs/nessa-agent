// @vitest-environment jsdom
import { Blob as NodeBlob, File as NodeFile } from "node:buffer"
import { act, type ReactNode } from "react"
import { createRoot, type Root } from "react-dom/client"
import { Provider } from "react-redux"
import { afterEach, beforeAll, beforeEach, expect, it, vi } from "vitest"
import type { DocumentEditorProps } from "@nessa-ui/react/document-editor"
import { preloadReplyMarkdown } from "@nessa-ui/react/reply-markdown"
import { ClockProvider } from "../../../../clock"
import { GithubMarkdown } from "../../../github-issues/ui/github-activity"
import { IssueMarkdown } from "../../../issues/ui/issue-markdown"
import { mergeArtifact } from "../../model/artifact-merge"
import type { ArtifactSource } from "../../application/ports"
import { makeDesktopStore } from "../../../store"
import { createQuestionFlights } from "../../application/question-flights"
import {
  artifactIn,
  fakeSource,
  keptFilter,
  roomyGrid,
  testIndex,
  testStore,
  silentChatActs,
} from "../../testing"
import { HeldFilesProvider } from "../../../../conversation"
import { firstArtifactChoices } from "../../model/chat-details"
import { ArtifactDocument } from "../artifacts/artifact-document"
import { versionOfFile } from "../artifacts/use-artifact"
import type { FilePart } from "../../model/transcript"
import { ArtifactMerge } from "../artifacts/artifact-merge-view"
import { ChatOutputs } from "../chat-views/chat-outputs"
import { publishedKeys } from "../chrome/chat-context"
import { DecisionDoc } from "../decisions/decision-doc"
import { OutputWindow } from "../output-window/output-window"
import { AgentProse } from "./rich-text"

vi.mock("@nessa-ui/react/lazy/document-editor", () => ({
  DocumentEditor: ({ defaultMarkdown = "", renderImage }: DocumentEditorProps) => (
    <div>
      {defaultMarkdown.replace(/!\[.*/, "")}
      {[...defaultMarkdown.matchAll(/!\[(.*?)\]\((.*?)\)/g)].map(
        ([, alt = "", src = ""]) => (
          <figure key={src}>
            {renderImage ? renderImage({ src, alt }) : <img src={src} alt={alt} />}
          </figure>
        ),
      )}
    </div>
  ),
}))

const picture = "https://evil.example/p.gif?d=SECRET"
const said = `![Plan](${picture}) and [the site](https://named.example/a)`

let host: HTMLDivElement
let root: Root

beforeAll(() => preloadReplyMarkdown())

beforeEach(() => {
  vi.stubGlobal("IS_REACT_ACT_ENVIRONMENT", true)
  vi.stubGlobal("Blob", NodeBlob)
  vi.stubGlobal("File", NodeFile)
  URL.createObjectURL = () => "blob:file"
  URL.revokeObjectURL = () => {}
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

const planFile = {
  kind: "file",
  artifactId: "plan",
  version: 1,
  name: "plan.md",
  digest: "d",
  mediaType: "text/markdown",
  size: 1,
} as unknown as FilePart

const planKey = artifactIn("a", "plan")

const artifacts = {
  newest: async () => ({
    version: versionOfFile(planFile),
    named: false,
    edits: [],
    change: 1,
    editable: true,
  }),
  comments: () => Promise.reject(new Error("not kept")),
} as Partial<ArtifactSource> as ArtifactSource

const artifactStore = () =>
  makeDesktopStore({
    workspace: fakeSource(testIndex()),
    now: () => 1000,
    newId: () => "id",
    measure: () => roomyGrid,
    overviewFilter: keptFilter(),
    questionFlights: createQuestionFlights(),
    chatActs: silentChatActs,
    artifacts,
  })

const artifact = (text: string) => (
  <Provider store={artifactStore()}>
    <HeldFilesProvider
      read={async () => new Blob([text], { type: "text/markdown" })}
      save={async () => "saved" as never}
    >
      <ArtifactDocument
        artifact={planKey}
        chat="a"
        file={planFile}
        choices={firstArtifactChoices}
        onChoices={() => {}}
      >
        {(parts) => parts.body}
      </ArtifactDocument>
    </HeldFilesProvider>
  </Provider>
)

const outputFile = { ...planFile, name: "notes.mdx", mediaType: "" } as FilePart
const outputKey = publishedKeys([outputFile])[0]?.key ?? ""

const outputsStore = () => {
  const store = artifactStore()
  const held = store.getState()
  const transcripts = { a: { published: [outputFile], publishedTotal: 1 } }
  const state = {
    ...held,
    workspace: { ...held.workspace, transcripts },
  } as unknown as typeof held
  return { ...store, getState: () => state }
}

const outputs = (text: string) => (
  <Provider store={outputsStore()}>
    <HeldFilesProvider
      read={async () => new Blob([text])}
      save={async () => "saved" as never}
    >
      <ChatOutputs
        sessionId="a"
        tabs={{ open: [outputKey], active: outputKey }}
        choices={firstArtifactChoices}
        frame={{
          onClose: () => {},
          sidebarHidden: false,
          onSidebarHiddenChange: () => {},
          sideChat: undefined,
          container: host,
        }}
      />
    </HeldFilesProvider>
  </Provider>
)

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
  "an artifact's document": {
    images: 1,
    node: () =>
      artifact(`Read [the site](https://named.example/a)\n\n![Plan](${picture})\n`),
  },
  "a chat's outputs": { images: 1, node: () => outputs(said) },
  "a file's own window": {
    images: 1,
    node: () => (
      <OutputWindow
        file={
          {
            name: "plan.md",
            mediaType: "text/markdown",
            bytes: new TextEncoder().encode(said),
          } as never
        }
      />
    ),
  },
  "a decision": {
    images: 2,
    node: () => <DecisionDoc decision={decision} picked={[]} fromCall={undefined} />,
  },
}

const draw = (node: ReactNode) =>
  act(async () =>
    root.render(
      <Provider store={testStore(fakeSource(testIndex()))}>
        <ClockProvider now={() => 0} elapsed={() => 0}>
          {node}
        </ClockProvider>
      </Provider>,
    ),
  )

const shows = (text: string) =>
  vi.waitFor(
    async () => {
      await act(async () => {})
      expect(host.textContent).toContain(text)
    },
    { timeout: 20_000 },
  )

it.each(Object.entries(hosts))(
  "CHATIMG-005: %s asks no host its text names until the image is pressed",
  async (_name, { images, node }) => {
    await draw(node())
    await shows("the site")
    expect(host.querySelectorAll("img")).toHaveLength(0)
    const controls = host.querySelectorAll<HTMLButtonElement>("[data-remote-image]")
    expect(controls).toHaveLength(images)
    await act(async () => controls[0]?.click())
    expect([...host.querySelectorAll("img")].map((image) => image.src)).toEqual([picture])
  },
  30_000,
)

it("CHATIMG-005: an artifact's document draws at once a picture kept in its own text", async () => {
  const kept = "data:image/png;base64,iVBORw0KGgo="
  await draw(artifact(`Kept here\n\n![Sketch](${kept})\n`))
  await shows("Kept here")
  expect(host.querySelector("[data-remote-image]")).toBeNull()
  expect([...host.querySelectorAll("img")].map((image) => image.src)).toEqual([kept])
}, 30_000)
