// @vitest-environment jsdom
import { act } from "react"
import { createRoot } from "react-dom/client"
import { beforeAll, beforeEach, expect, it } from "vitest"
import { preloadReplyMarkdown } from "@nessa-ui/react/reply-markdown"
import { transcriptFrom } from "../../adapters/gateway/gateway-views"
import { view } from "../../adapters/gateway/fake-gateway"
import {
  sampleSecretsGateway,
  SecretsProvider,
  withNamesOutOfMaths,
} from "../../../secrets"
import { Message } from "./message"
import { AgentProse } from "./rich-text"

// Agent replies are drawn by Words, which the kit loads on first draw.
beforeAll(() => preloadReplyMarkdown())

beforeEach(() => {
  ;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true
})

/**
 * A reply as the gateway streams it: one provider message in fragments that
 * break mid-line and mid-link, so the structure exists only once they are
 * joined, exactly as written.
 */
const fragments = [
  "## Where to go\n\nThree places worth a day:\n\n",
  "- [Old Montreal](https://example.com/old) — cobbled streets\n",
  "- **Mount Royal Park** — the view, `free`\n\n",
  "1. Morning\n2. Afternoon\n\nSee the [official ",
  "site](https://example.com/site).\nA line after a break.\n\n",
  "```sh\necho hi\n```\n",
]

async function drawn(parts: readonly string[]) {
  const transcript = transcriptFrom(
    view("c", {
      messages: [
        {
          turn: 0,
          turnId: "e1",
          userText: "Plan a day",
          attachments: [],
          files: [],
          status: "completed",
          parts: parts.map((text, offset) => ({
            offset,
            kind: "text" as const,
            text,
            toolId: "",
            noticeId: "",
            messageId: "m1",
          })),
        },
      ],
    }),
    1,
    () => 1,
    1000,
  )
  const agent = transcript.messages.find((message) => message.role === "agent")
  if (!agent) throw new Error("no agent message")
  const host = document.createElement("div")
  document.body.append(host)
  const root = createRoot(host)
  await act(async () =>
    root.render(<Message sessionId="c" message={agent} isNew={false} />),
  )
  const body = host.querySelector(".workspace-message-body")
  if (!body) throw new Error("no message body")
  return {
    body,
    async dispose() {
      await act(async () => root.unmount())
      host.remove()
    },
  }
}

it("draws an agent's Markdown reply as blocks, not one run-on paragraph", async () => {
  const { body, dispose } = await drawn(fragments)
  try {
    expect(body.querySelector("h2")?.textContent).toBe("Where to go")
    const bullets = [...body.querySelectorAll("ul > li")]
    expect(bullets.map((item) => item.textContent)).toEqual([
      "Old Montreal — cobbled streets",
      "Mount Royal Park — the view, free",
    ])
    expect(bullets[1]?.querySelector("strong")?.textContent).toBe("Mount Royal Park")
    expect(bullets[1]?.querySelector("code")?.textContent).toBe("free")
    expect([...body.querySelectorAll("ol > li")].map((item) => item.textContent)).toEqual(
      ["Morning", "Afternoon"],
    )
    const links = [...body.querySelectorAll("a")].map((link) => [
      link.textContent,
      link.getAttribute("href"),
      link.getAttribute("target"),
    ])
    expect(links).toEqual([
      ["Old Montreal", "https://example.com/old", null],
      ["official site", "https://example.com/site", null],
    ])
    // A single newline inside a paragraph is a soft break; blank lines part paragraphs.
    const paragraphs = [...body.querySelectorAll(":scope > div > p")].map(
      (p) => p.textContent,
    )
    expect(paragraphs).toEqual([
      "Three places worth a day:",
      "See the official site.\nA line after a break.",
    ])
    expect(body.textContent).not.toContain("](")
    expect(body.textContent).not.toContain("## ")
    // Fenced code goes to the design system's code surface, which highlights lazily.
    expect(body.querySelector("[data-slot=code-block]")).not.toBeNull()
  } finally {
    await dispose()
  }
})

it("renders no HTML the agent wrote, and no script link", async () => {
  const { body, dispose } = await drawn([
    '<a href="https://example.com" target="_blank">raw</a> and [x](javascript:alert(1))',
  ])
  try {
    expect(body.querySelector("a[target]")).toBeNull()
    expect(
      [...body.querySelectorAll("a")].some((link) =>
        (link.getAttribute("href") ?? "").startsWith("javascript:"),
      ),
    ).toBe(false)
  } finally {
    await dispose()
  }
})

it("draws nothing for a reply that is only whitespace so far", async () => {
  const { body, dispose } = await drawn(["\n\n"])
  try {
    expect(body.querySelector("[data-slot=reply-markdown]")).toBeNull()
  } finally {
    await dispose()
  }
})

function streamed() {
  const host = document.createElement("div")
  document.body.append(host)
  const root = createRoot(host)
  const prose = () => host.querySelector(".workspace-prose")?.textContent ?? ""
  const draw = (text: string, working: boolean, isNew: boolean) =>
    act(async () =>
      root.render(
        <Message
          sessionId="c"
          isNew={isNew}
          message={{
            id: "r",
            role: "agent",
            at: 1,
            parts: [{ kind: "text", text }],
            ...(working ? { working: true as const } : {}),
          }}
        />,
      ),
    )
  const frame = () => act(async () => new Promise((done) => setTimeout(done, 20)))
  const done = async () => {
    await act(async () => root.unmount())
    host.remove()
  }
  return { host, prose, draw, frame, done }
}

it("reveals a new reply's words over frames, and its last words never go back", async () => {
  const view = streamed()
  await view.draw("Three places ", true, true)
  // Its first chunk, like any burst, is released over frames, not set down in one.
  expect(view.prose()).not.toBe("Three places ")
  // Revealed in full before more arrives: the reveal has caught up.
  for (let wait = 0; wait < 60 && view.prose().trim() !== "Three places"; wait++)
    await view.frame()
  expect(view.prose().trim()).toBe("Three places")
  // The last words land with the turn's end, in one render.
  await view.draw("Three places worth a day.", false, true)
  const seen = [view.prose().length]
  // Watched past the reveal and its fades, not only until it first reads whole.
  for (let wait = 0; wait < 80; wait++) {
    await view.frame()
    seen.push(view.prose().length)
  }
  expect(seen).toEqual([...seen].sort((a, b) => a - b))
  expect(view.prose()).toBe("Three places worth a day.")
  // Every fade finished, the reply is plain text again.
  expect(view.host.querySelector(".workspace-prose span")).toBeNull()
  await view.done()
})

it("shows at once what a reply already said when it is opened mid-stream", async () => {
  const view = streamed()
  await view.draw("Three places worth a day.", true, false)
  expect(view.prose()).toBe("Three places worth a day.")
  await view.done()
})

it("draws one prose block across an invisible tool part in both Detailed and Compact views", async () => {
  const transcript = transcriptFrom(
    view("c", {
      messages: [
        {
          turn: 0,
          turnId: "e1",
          userText: "Explain",
          attachments: [],
          files: [],
          status: "completed",
          parts: [
            {
              offset: 0,
              kind: "text",
              text: "The sentence stays ",
              toolId: "",
              noticeId: "",
              messageId: "m1",
            },
            {
              offset: 1,
              kind: "tool",
              text: "",
              toolId: "missing-tool",
              noticeId: "",
            },
            {
              offset: 2,
              kind: "text",
              text: "in one paragraph.",
              toolId: "",
              noticeId: "",
              messageId: "m1",
            },
          ],
        },
      ],
    }),
    1,
    () => 1,
    1000,
  )
  const agent = transcript.messages.find((message) => message.role === "agent")
  if (!agent) throw new Error("no agent message")
  for (const mode of ["detailed", "compact"] as const) {
    const host = document.createElement("div")
    document.body.append(host)
    const root = createRoot(host)
    try {
      await act(async () =>
        root.render(<Message sessionId="c" message={agent} isNew={false} view={mode} />),
      )
      const blocks = [...host.querySelectorAll("[data-slot=reply-markdown]")]
      expect(blocks).toHaveLength(1)
      expect(blocks[0]?.querySelectorAll("p")).toHaveLength(1)
      expect(blocks[0]?.textContent?.trim()).toBe("The sentence stays in one paragraph.")
    } finally {
      await act(async () => root.unmount())
      host.remove()
    }
  }
})

it("merges same-messageId text in Compact view when steps are hidden, and keeps distinct messages separate", async () => {
  window.matchMedia ??= ((query: string) => ({
    matches: false,
    media: query,
    addEventListener() {},
    removeEventListener() {},
  })) as unknown as typeof window.matchMedia
  const agent = {
    id: "r1",
    role: "agent" as const,
    at: 1,
    parts: [
      { kind: "text" as const, text: "First half ", messageId: "m1" },
      { kind: "step" as const, step: "read" as const, label: "Read", id: "t1" },
      { kind: "text" as const, text: "second half.", messageId: "m1" },
      { kind: "step" as const, step: "read" as const, label: "Read 2", id: "t2" },
      { kind: "text" as const, text: "Next message.", messageId: "m2" },
    ],
  }
  const host = document.createElement("div")
  document.body.append(host)
  const root = createRoot(host)
  try {
    await act(async () =>
      root.render(
        <Message sessionId="c" message={agent} isNew={false} view="detailed" />,
      ),
    )
    expect(host.querySelectorAll("[data-slot=reply-markdown]")).toHaveLength(3)

    await act(async () =>
      root.render(<Message sessionId="c" message={agent} isNew={false} view="compact" />),
    )
    const compactBlocks = [...host.querySelectorAll("[data-slot=reply-markdown]")]
    expect(compactBlocks).toHaveLength(2)
    expect(compactBlocks[0]?.textContent?.trim()).toBe("First half second half.")
    expect(compactBlocks[1]?.textContent?.trim()).toBe("Next message.")
  } finally {
    await act(async () => root.unmount())
    host.remove()
  }
})

it("[NAMEDSECRET-014|test|names-are-not-maths] draws every kept name in a reply as a pill", async () => {
  const saved = (name: string) => ({ name, lastFour: "7Key", keptIn: "vault" as const })
  const gateway = sampleSecretsGateway([saved("ONE_KEY"), saved("TWO_KEY")])
  const host = document.createElement("div")
  const root = createRoot(host)
  const show = async (text: string) => {
    await act(async () =>
      root.render(
        <SecretsProvider value={gateway}>
          <AgentProse text={text} />
        </SecretsProvider>,
      ),
    )
    const pills = [...host.querySelectorAll<HTMLElement>("[data-key-pill]")]
    return [pills.map((pill) => pill.dataset.keyPill), host.textContent?.trim()]
  }
  const both = ["ONE_KEY", "TWO_KEY"]
  expect(await show("Use $ONE_KEY and `$TWO_KEY`.")).toEqual([
    both,
    "Use ONE_KEY and TWO_KEY.",
  ])
  expect(await show('"$ONE_KEY" or "$TWO_KEY"')).toEqual([both, '"ONE_KEY" or "TWO_KEY"'])
  expect(await show("`echo $ONE_KEY` then $HOME")).toEqual([
    [],
    "echo $ONE_KEY then $HOME",
  ])
  act(() => root.unmount())
})

it("[NAMEDSECRET-014|test|code-stays-as-written] takes names out of maths only outside code", () => {
  const names = new Set(["KEY"])
  const out = (text: string) => withNamesOutOfMaths(text, names)
  expect(out("$KEY, `$KEY` and ``a ` $KEY``")).toBe("\\$KEY, `$KEY` and ``a ` $KEY``")
  expect(out("$KEY\n```sh\necho $KEY\n```\n${KEY} $5")).toBe(
    "\\$KEY\n```sh\necho $KEY\n```\n\\${KEY} $5",
  )
  for (const same of [
    "~~~sh\necho $KEY\n~~~",
    "Run:\n\n    echo $KEY",
    "- one\n\n\techo $KEY",
    "````\n```\necho $KEY\n```\n````",
    "> ```sh\n> echo $KEY\n> ```",
    "```sh\necho $KEY",
    "```sh\necho $KEY `",
    "```",
    "a stray ` here\n\n`$KEY`",
    "`over\n$KEY` lines",
    "\\$KEY",
    "$OTHER and $5",
  ])
    expect(out(same)).toBe(same)
})
