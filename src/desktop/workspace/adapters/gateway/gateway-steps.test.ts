/** A gateway tool call as a step of its message: kind, status, times on this device's clock, input, and an edit's diff. */
import { describe, expect, it } from "vitest"
import type { ConversationTool } from "@nessa/client/internal"
import { askedReason, lineDelta, toolStep } from "./gateway-steps"

const tool = (change: Partial<ConversationTool> = {}): ConversationTool => ({
  executionId: "e1",
  toolId: "t1",
  title: "Run pnpm test",
  kind: "execute",
  status: "completed",
  details: "",
  input: "",
  ...change,
})

// The gateway's clock reads 10 s ahead of this device's.
const clock = { turnEnded: false, serverNowMs: 1_000_000, receivedAtMs: 990_000 }

describe("why an agent asks for a command", () => {
  const args = JSON.stringify({ command: "cargo test", reason: " Check the retry fix " })

  it.each([
    "mcp__nessa__shell",
    "mcp.nessa.shell",
    "nessa.shell",
    "nessa_shell",
    "nessa/shell",
  ])("is the reason given to Nessa's shell, named %s", (name) =>
    expect(askedReason(name, args)).toBe("Check the retry fix"),
  )

  it("is read from Codex's wrapped arguments, whose review is named by its kind", () => {
    const wrapped = JSON.stringify({
      server: "nessa",
      tool: "shell",
      arguments: { command: "cargo test", reason: "Check the retry fix" },
    })
    expect(askedReason("execute", wrapped)).toBe("Check the retry fix")
  })

  it.each([
    ["another tool", "Bash", args],
    ["another server's shell", "mcp__other__shell", args],
    [
      "another server in Codex's wrapping",
      "execute",
      `{"server":"other","tool":"shell","arguments":${args}}`,
    ],
    [
      "another server passed Codex's wrapping",
      "mcp__other__run",
      `{"server":"nessa","tool":"shell","arguments":${args}}`,
    ],
    ["a call with no reason", "nessa_shell", '{"command":"cargo test"}'],
    ["a blank reason", "nessa_shell", '{"command":"cargo test","reason":" "}'],
    ["arguments that are not JSON", "nessa_shell", "cargo test"],
  ])("is nothing for %s", (_, name, input) =>
    expect(askedReason(name, input)).toBeUndefined(),
  )
})

describe("a tool call as a step", () => {
  it("carries its times onto this device's clock, with its input and what it printed", () => {
    expect(
      toolStep(
        tool({
          startedAtMs: 999_000,
          endedAtMs: 999_400,
          input: '{"command":"pnpm test"}',
          details: "ok\n",
        }),
        clock,
      ),
    ).toEqual({
      kind: "step",
      step: "run",
      label: "Run pnpm test",
      id: "t1",
      status: "completed",
      startedAtMs: 989_000,
      endedAtMs: 989_400,
      input: '{"command":"pnpm test"}',
      output: "ok\n",
    })
  })

  it("leaves out what the gateway did not keep: times of an older call, an empty input or output", () => {
    const step = toolStep(tool(), clock)
    expect(step).toEqual({
      kind: "step",
      step: "run",
      label: "Run pnpm test",
      id: "t1",
      status: "completed",
    })
  })

  it("calls a call still at work once its turn ended stopped, and keeps any other status", () => {
    const at = (status: string, turnEnded: boolean) =>
      toolStep(tool({ status }), { ...clock, turnEnded }).status
    expect(at("pending", false)).toBe("pending")
    expect(at("running", false)).toBe("running")
    expect(at("running", true)).toBe("stopped")
    expect(at("pending", true)).toBe("stopped")
    expect(at("failed", true)).toBe("failed")
    // A status this window does not know reads as finished.
    expect(at("cancelled", false)).toBe("completed")
  })

  it("draws the first file it changed and counts lines across them all", () => {
    const step = toolStep(
      tool({
        kind: "edit",
        title: "Edit sign.sh",
        details: "Applied with a warning\nFile: ci/sign.sh\n…",
        changes: [
          { path: "ci/sign.sh", before: "a\nb", after: "a\nc\nd", cut: false },
          // Created: nothing before it.
          { path: "ci/new.sh", after: "x", cut: false },
        ],
      }),
      clock,
    )
    expect(step).toMatchObject({
      step: "edit",
      diff: { filename: "ci/sign.sh", from: "a\nb", to: "a\nc\nd" },
      added: 3,
      removed: 1,
    })
    // What else it reported beside the change stays its output.
    expect(step.output).toBe("Applied with a warning\nFile: ci/sign.sh\n…")
  })

  it("counts no lines once a side of a change was cut", () => {
    const step = toolStep(
      tool({
        kind: "edit",
        changes: [{ path: "a", before: "x", after: "y", cut: true }],
      }),
      clock,
    )
    // The trace says the diff shows only the file's start.
    expect(step.diff).toEqual({ filename: "a", from: "x", to: "y", cut: true })
    expect(step.added).toBeUndefined()
    expect(step.removed).toBeUndefined()
  })

  it("counts no lines when the list leaves out files the call changed", () => {
    const step = toolStep(
      tool({
        kind: "edit",
        changes: [{ path: "a", before: "x", after: "y", cut: false }],
        changesCut: true,
      }),
      clock,
    )
    expect(step.diff).toEqual({ filename: "a", from: "x", to: "y" })
    expect(step.added).toBeUndefined()
    expect(step.removed).toBeUndefined()
  })

  it("keeps the details of a call that changed no file as what it printed", () => {
    const step = toolStep(tool({ kind: "edit", details: "Applied 3 hunks" }), clock)
    expect(step.diff).toBeUndefined()
    expect(step.output).toBe("Applied 3 hunks")
  })
})

describe("an edit's line counts", () => {
  it("counts a moved line as neither added nor removed", () => {
    expect(lineDelta({ filename: "a", from: "x\ny\nz", to: "z\nx\ny" })).toEqual({
      added: 0,
      removed: 0,
    })
    expect(lineDelta({ filename: "a", from: "", to: "x\ny" })).toEqual({
      added: 2,
      removed: 0,
    })
    // The closing newline is not a line; a blank line before it is.
    expect(lineDelta({ filename: "a", from: "", to: "x\n" })).toEqual({
      added: 1,
      removed: 0,
    })
    expect(lineDelta({ filename: "a", from: "x\n\n", to: "" })).toEqual({
      added: 0,
      removed: 2,
    })
  })
})

it("keeps only gateway-associated background calls running after their turn ends", () => {
  const ended = { ...clock, turnEnded: true }
  const background = toolStep(
    tool({ status: "running", backgroundTaskId: "build" }),
    ended,
  )
  expect(background.status).toBe("running")
  expect(background.backgroundTaskId).toBe("build")
  expect(toolStep(tool({ status: "running" }), ended).status).toBe("stopped")
  expect(
    toolStep(
      tool({ status: "completed", backgroundTaskId: "build", endedAtMs: 1_000_100 }),
      ended,
    ),
  ).toMatchObject({ status: "completed", endedAtMs: 990_100 })
})

describe("a call to Nessa's shell", () => {
  const shell = (change: Partial<ConversationTool>) =>
    toolStep(tool({ title: "mcp__nessa__shell", ...change }), clock).label
  const mcp = (argumentsJson?: string) => ({
    server: "nessa",
    tool: "shell",
    ...(argumentsJson === undefined ? {} : { argumentsJson }),
  })

  it("reads as the reason the agent gave, from the arguments the gateway carried", () => {
    expect(
      shell({
        mcp: mcp('{"command":"ls -la","reason":"List channel folders"}'),
        input: '{"command":"ls -la","reason":"Something older"}',
      }),
    ).toBe("List channel folders")
  })

  it("reads the reason from the agent's input until the gateway carried arguments", () => {
    expect(shell({ mcp: mcp(), input: '{"command":"ls","reason":" List files "}' })).toBe(
      "List files",
    )
    expect(
      shell({
        mcp: mcp(),
        input:
          '{"server":"nessa","tool":"shell","arguments":{"command":"ls","reason":"List files"}}',
      }),
    ).toBe("List files")
    expect(
      shell({ title: "nessa_shell", input: '{"command":"ls","reason":"List files"}' }),
    ).toBe("List files")
  })

  it("keeps the tool's name when no reason was given", () => {
    expect(shell({ mcp: mcp('{"command":"ls"}') })).toBe("mcp__nessa__shell")
    expect(shell({ mcp: mcp('{"command":"ls","reason":"  "}') })).toBe(
      "mcp__nessa__shell",
    )
    expect(shell({ mcp: mcp("not json"), input: "" })).toBe("mcp__nessa__shell")
  })

  it("leaves another tool's reason alone", () => {
    expect(
      toolStep(
        tool({
          title: "reject",
          mcp: { server: "github", tool: "shell", argumentsJson: '{"reason":"Spam"}' },
        }),
        clock,
      ).label,
    ).toBe("reject")
  })
})

it("maps subagent tool steps onto the parent step on this device's clock", () => {
  const step = toolStep(
    tool({
      title: "Agent",
      kind: "other",
      status: "running",
      steps: [
        {
          toolId: "sub-1",
          title: "Read src/main.rs",
          kind: "read",
          status: "completed",
          startedAtMs: 999_100,
          endedAtMs: 999_300,
        },
        {
          toolId: "sub-2",
          title: "Grep foo",
          kind: "search",
          status: "running",
          startedAtMs: 999_400,
        },
      ],
      stepsCut: true,
    }),
    clock,
  )
  expect(step.stepsCut).toBe(true)
  expect(step.steps).toEqual([
    {
      kind: "step",
      step: "read",
      label: "Read src/main.rs",
      id: "sub-1",
      status: "completed",
      startedAtMs: 989_100,
      endedAtMs: 989_300,
    },
    {
      kind: "step",
      step: "search",
      label: "Grep foo",
      id: "sub-2",
      status: "running",
      startedAtMs: 989_400,
    },
  ])
  const ended = toolStep(
    tool({
      title: "Agent",
      status: "running",
      steps: [{ toolId: "sub-2", title: "Grep foo", kind: "search", status: "running" }],
    }),
    { ...clock, turnEnded: true },
  )
  expect(ended.steps?.[0]?.status).toBe("stopped")
  for (const status of ["completed", "failed"] as const) {
    const parentDone = toolStep(
      tool({
        title: "Agent",
        status,
        steps: [
          { toolId: "sub-2", title: "Grep foo", kind: "search", status: "running" },
        ],
      }),
      clock,
    )
    expect(parentDone.steps?.[0]?.status).toBe("stopped")
  }
})

describe("a call to Nessa's thread tools names its thread", () => {
  const made = "0a1b2c3d-1111-4222-8333-444455556666"
  const call = (tool: string, change: Partial<ConversationTool> = {}) =>
    toolStep(
      {
        executionId: "e1",
        toolId: "t1",
        title: tool,
        kind: "other",
        status: "completed",
        details: "",
        input: "",
        mcp: { server: "nessa-agents", tool },
        ...change,
      },
      clock,
    ).detail

  it("create_thread names the thread it answered, bare or quoted inside the harness's wrapping", () => {
    expect(
      call("create_thread", { details: `{"threadId":"${made}","stage":"created"}` }),
    ).toBe(made)
    expect(
      call("create_thread", {
        details: `[{"type":"text","text":"{\\"threadId\\":\\"${made}\\",\\"requestId\\":null}"}]`,
      }),
    ).toBe(made)
  })

  it("create_thread's structured answer decides when the harness passed it on, its text never", () => {
    const other = "99999999-1111-4222-8333-444455556666"
    expect(
      call("create_thread", {
        structuredContent: JSON.stringify({ threadId: made, stage: "created" }),
        details: `{"threadId":"${other}"}`,
      }),
    ).toBe(made)
    expect(
      call("create_thread", {
        structuredContent: JSON.stringify({ error: "thread_limit_reached" }),
        details: `{"threadId":"${other}"}`,
      }),
    ).toBeUndefined()
  })

  it("names none for a create_thread that did not finish, or answered no thread", () => {
    expect(
      call("create_thread", { status: "running", details: `{"threadId":"${made}"}` }),
    ).toBeUndefined()
    expect(
      call("create_thread", { details: '{"error":"thread_limit_reached"}' }),
    ).toBeUndefined()
  })

  it("a call given a thread names that thread, from the arguments the gateway saw or the agent reported", () => {
    expect(
      call("send_message", {
        mcp: {
          server: "nessa-agents",
          tool: "send_message",
          argumentsJson: JSON.stringify({ threadId: made, message: "go" }),
        },
      }),
    ).toBe(made)
    expect(
      call("close_thread", {
        input: JSON.stringify({
          server: "nessa-agents",
          tool: "close_thread",
          arguments: { threadId: made },
        }),
      }),
    ).toBe(made)
  })

  it("knows a thread tool by its title where the harness named no server", () => {
    const bare = { mcp: undefined, details: `{"threadId":"${made}"}` }
    expect(call("create_thread", bare)).toBe(made)
    expect(
      call("create_thread", { ...bare, title: "mcp__nessa-agents__create_thread" }),
    ).toBe(made)
    expect(
      call("create_thread", { ...bare, title: "mcp__nessa_agents__create_thread" }),
    ).toBe(made)
    expect(
      call("create_thread", { ...bare, title: "mcp__slack__create_thread" }),
    ).toBeUndefined()
    expect(call("create_thread", { ...bare, title: "Read a.ts" })).toBeUndefined()
  })

  it("names none for another server's tool, or an argument that is not a thread id", () => {
    expect(
      call("send_message", {
        mcp: {
          server: "slack",
          tool: "send_message",
          argumentsJson: JSON.stringify({ threadId: made }),
        },
      }),
    ).toBeUndefined()
    expect(
      call("send_message", {
        mcp: {
          server: "nessa-agents",
          tool: "send_message",
          argumentsJson: '{"threadId":"constructor"}',
        },
      }),
    ).toBeUndefined()
  })
})

describe("a browser tool call that asked first", () => {
  const browser = (tool: string, structured: unknown, argumentsJson = "{}") =>
    toolStep(
      {
        executionId: "e1",
        toolId: "t1",
        title: tool,
        kind: "other",
        status: "completed",
        details: "",
        input: "",
        mcp: { server: "nessa-agents", tool, argumentsJson },
        structuredContent: JSON.stringify(structured),
      },
      clock,
    ).browser

  it("[BROWSER-038|test|folded-from-result] folds from the result's answer and site, never the card", () => {
    expect(browser("browser_read", { site: "wiki.test", asked: "allowed_once" })).toEqual(
      {
        tool: "browser_read",
        answered: "allowed_once",
        site: "wiki.test",
      },
    )
    expect(
      browser(
        "browser_act",
        { error: "denied", asked: "denied" },
        JSON.stringify({ site: "expenses.test" }),
      ),
    ).toEqual({ tool: "browser_act", answered: "denied", site: "expenses.test" })
    expect(
      browser(
        "browser_navigate",
        { error: "review_ended", asked: "ended" },
        JSON.stringify({ url: "https://news.test/a" }),
      ),
    ).toEqual({ tool: "browser_navigate", answered: "ended", site: "news.test" })
  })

  it("[BROWSER-038|test|folded-from-result] reads a harness that passes only the call's title and text", () => {
    const step = toolStep(
      {
        executionId: "e1",
        toolId: "t1",
        title: "browser_act",
        kind: "execute",
        status: "completed",
        details: JSON.stringify({ outcome: "ok", asked: "allowed_always" }),
        input: JSON.stringify({ tab: "web:1", site: "wiki.test" }),
      },
      clock,
    )
    expect(step.browser).toEqual({
      tool: "browser_act",
      answered: "allowed_always",
      site: "wiki.test",
    })
    const wrapped = toolStep(
      {
        executionId: "e1",
        toolId: "t2",
        title: "mcp__nessa-agents__browser_navigate",
        kind: "execute",
        status: "completed",
        details: JSON.stringify([
          {
            type: "text",
            text: JSON.stringify({ site: "https://wiki.test/", asked: "allowed_once" }),
          },
        ]),
        input: "",
      },
      clock,
    )
    expect(wrapped.browser).toEqual({
      tool: "browser_navigate",
      answered: "allowed_once",
      site: "wiki.test",
    })
  })

  it("has no folded line for a call that never asked, or a tool that is not Nessa's", () => {
    expect(browser("browser_read", { site: "wiki.test" })).toBeUndefined()
    expect(browser("create_thread", { asked: "allowed_once" })).toBeUndefined()
  })
})
