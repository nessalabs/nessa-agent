import { describe, expect, expectTypeOf, it, vi } from "vitest"
import manifest from "../../../../protocol/product/manifest.json"
import type { NessaPage } from "../presentation/nessa-page.js"
import { PageLink } from "../application/page-link.js"
import { PageSession } from "../application/page-session.js"
import { internalMethods, type pluginGroups } from "../generated/product-groups.js"
import type { ProductMethods } from "../generated/product-methods.js"
import { lastingConnectionContract } from "../ports/testing/connection-contract.js"
import { NessaRpcError } from "../ports/rpc-error.js"
import { conversationWorkspaceTimeoutMs } from "../domain/agent-budgets.js"
import { NessaAnswerShapeError } from "../protocol/product-shape.js"
import { openNessaPage } from "./page-client.js"

interface Said {
  readonly id?: string
  readonly method: string
  readonly params?: Record<string, unknown>
}

function page() {
  const said: Said[] = []
  const wear = vi.fn()
  let hear: (message: unknown) => void = () => {}
  const nessa = openNessaPage({
    port: {
      post: (message) => said.push(structuredClone(message) as Said),
      listen: (handler) => {
        hear = handler
      },
    },
    theme: "light",
    wear,
    random: (bytes) => crypto.getRandomValues(bytes),
  })
  return {
    nessa,
    said,
    wear,
    tell: (method: string, params: unknown) => hear({ jsonrpc: "2.0", method, params }),
    answer: (at: number, result: unknown) =>
      hear({ jsonrpc: "2.0", id: said[at]?.id, result }),
    refuse: (at: number, data: unknown) =>
      hear({
        jsonrpc: "2.0",
        id: said[at]?.id,
        error: { code: -32000, message: "refused", data },
      }),
    hear: (message: unknown) => hear(message),
  }
}

const projectId = "ch_abcdefgh27"
const chat = "0b7f0f0e-3c3e-4b8e-9d5a-3f1f0a1b2c3d"
const context = { view: "main", place: "pane", projectId }
const command = { id: "start", reference: { kind: "chat", conversationId: chat } }

describe("a call from a plugin's page", () => {
  it("[FOLLOW-024|test|a-client-that-is-told-nothing-refuses] refuses to follow at once, and asks nothing", async () => {
    const { nessa, said } = page()
    await expect(nessa.client.agents.follow().next()).rejects.toMatchObject({
      name: "Refusal",
      code: "not_supported",
      applied: "no",
    })
    expect(said).toEqual([])
  })

  it("[PAGECLIENT-002|test|call-is-relayed] is one nessa/call, answered with what the gateway answered", async () => {
    const { nessa, said, answer } = page()
    const written = nessa.client.appRecords.write({ key: "runs/1", json: "{}" })
    expect(said).toEqual([
      {
        jsonrpc: "2.0",
        id: expect.any(String),
        method: "nessa/call",
        params: { method: "record.write", params: { key: "runs/1", json: "{}" } },
      },
    ])
    answer(0, { revision: 4 })
    await expect(written).resolves.toEqual({ revision: 4 })
  })

  it.each([
    ["record.list", (nessa) => nessa.client.appRecords.list()],
    ["record.read", (nessa) => nessa.client.appRecords.read({ key: "a" })],
    ["record.delete", (nessa) => nessa.client.appRecords.delete({ key: "a" })],
    [
      "artifact.save",
      (nessa) =>
        nessa.client.artifacts.save({
          projectId,
          requestId: "r",
          name: "Notes",
          mediaType: "text/plain",
          content: "x",
        }),
    ],
  ] satisfies [string, (nessa: ReturnType<typeof page>["nessa"]) => Promise<unknown>][])(
    "[PAGECLIENT-002|test|call-is-relayed] sends %s",
    async (method, ask) => {
      const { nessa, said, refuse } = page()
      const asked = ask(nessa)
      expect(said[0]?.params?.method).toBe(method)
      refuse(0, { code: "forbidden" })
      await expect(asked).rejects.toMatchObject({ code: "forbidden" })
    },
  )

  it("[PAGECLIENT-002|test|params-as-json] drops what JSON drops, and refuses params that are no object", async () => {
    const { nessa, said } = page()
    void nessa.client.appRelay.call("issue.list", { projectId, status: undefined })
    expect(said[0]?.params).toStrictEqual({ method: "issue.list", params: { projectId } })
    await expect(nessa.client.appRelay.call("issue.list", undefined)).rejects.toThrow(
      "RPC params must be an object",
    )
    expect(said).toHaveLength(1)
  })

  it("[PAGECLIENT-002|test|wait-reaches-the-session] says how long the client would wait, only when it asks for longer", async () => {
    const { nessa, said } = page()
    void nessa.client.conversation.create({ channelId: projectId })
    void nessa.client.conversation.create()
    expect(said[0]?.params?.atLeastMs).toBe(conversationWorkspaceTimeoutMs)
    expect(said[1]?.params).not.toHaveProperty("atLeastMs")
    expect(said[0]?.params?.params).toMatchObject({
      conversationId: expect.stringMatching(
        /^[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/,
      ),
    })
  })

  it("[PAGECLIENT-002|test|answer-checked] rejects an answer its method does not declare", async () => {
    const { nessa, answer } = page()
    const read = nessa.client.appRecords.write({ key: "a", json: "1" })
    answer(0, { revision: "four" })
    await expect(read).rejects.toBeInstanceOf(NessaAnswerShapeError)
  })

  const ticket = "a".repeat(64)
  const held = { digest: `sha256:${"b".repeat(64)}`, mimeType: "text/markdown" }

  it("[PAGECLIENT-007|test|uploads-in-pieces] sends an upload over its session, one piece after another", async () => {
    const { nessa, said, answer } = page()
    const bytes = new Uint8Array(32_768 + 3).fill(7)
    const kept = nessa.client.attachments.upload(ticket, {
      mimeType: held.mimeType,
      bytes: new Blob([bytes]),
    })
    await vi.waitFor(() => expect(said).toHaveLength(1))
    expect(said[0]?.params).toMatchObject({
      method: "attachment.write",
      params: { ticket, offset: 0, last: false },
    })
    answer(0, { received: 32_768, digest: null, mimeType: null, size: null })
    await vi.waitFor(() => expect(said).toHaveLength(2))
    expect(said[1]?.params?.params).toEqual({
      ticket,
      offset: 32_768,
      data: "BwcH",
      last: true,
    })
    answer(1, { received: bytes.length, ...held, size: bytes.length })
    await expect(kept).resolves.toEqual({ ...held, size: bytes.length })
  })

  it("[PAGECLIENT-007|test|uploads-in-pieces] stops when a piece was not taken whole", async () => {
    const { nessa, said, answer } = page()
    const upload = nessa.client.attachments.upload(ticket, {
      mimeType: held.mimeType,
      bytes: new Blob([new Uint8Array(40_000)]),
    })
    await vi.waitFor(() => expect(said).toHaveLength(1))
    answer(0, { received: 5, digest: null, mimeType: null, size: null })
    await expect(upload).rejects.toMatchObject({ code: "unexpected_response" })
    expect(said).toHaveLength(1)
  })

  it.each([
    ["upload_ticket_invalid", "ticket_invalid"],
    ["upload_failed", "upload_unresolved"],
    ["attachment_storage_unavailable", "storage_unavailable"],
    ["temporarily_unavailable", "temporarily_unavailable"],
  ])("[PAGECLIENT-007|test|upload-refusal-named] names %s as %s", async (sent, named) => {
    const { nessa, said, refuse } = page()
    const upload = nessa.client.attachments.upload(ticket, {
      mimeType: held.mimeType,
      bytes: new Blob(["x"]),
    })
    await vi.waitFor(() => expect(said).toHaveLength(1))
    refuse(0, { code: sent })
    await expect(upload).rejects.toMatchObject({ code: named })
  })

  it.each(["forbidden", "app_session_closed", "too_many_requests"])(
    "[PAGECLIENT-007|test|upload-refusal-named] keeps the window's own %s readable",
    async (code) => {
      const { nessa, said, refuse } = page()
      const upload = nessa.client.attachments.upload(ticket, {
        mimeType: held.mimeType,
        bytes: new Blob(["x"]),
      })
      await vi.waitFor(() => expect(said).toHaveLength(1))
      refuse(0, { code })
      const cause = await upload.catch((error: unknown) => error)
      expect(nessa.refusal(cause)).toBe(code)
    },
  )

  it("[PAGECLIENT-003|test|refusal-keeps-code-and-details] rejects with the gateway's code, message and details", async () => {
    const { nessa, refuse } = page()
    const write = nessa.client.appRecords.write({ key: "a", json: "1", ifRevision: 1 })
    refuse(0, {
      code: "app_record_conflict",
      message: "It changed",
      details: { revision: 7 },
    })
    const cause = await write.catch((error: unknown) => error)
    expect(cause).toBeInstanceOf(NessaRpcError)
    expect(cause).toMatchObject({
      code: "app_record_conflict",
      message: "It changed",
      details: { revision: 7 },
    })
  })

  it("[PAGECLIENT-003|test|refusal-keeps-code-and-details] says the code when no message came, and unavailable when no code did", async () => {
    const { nessa, refuse } = page()
    const closed = nessa.client.appRecords.read({ key: "a" })
    refuse(0, { code: "app_session_closed" })
    await expect(closed).rejects.toMatchObject({
      code: "app_session_closed",
      message: "app_session_closed",
    })
    const odd = nessa.client.appRecords.read({ key: "a" })
    refuse(1, undefined)
    await expect(odd).rejects.toMatchObject({ code: "unavailable" })
  })

  it.each([
    ["forbidden", false],
    ["too_many_requests", false],
    ["request_too_large", false],
    ["app_session_closed", true],
    ["app_unavailable", true],
    ["unavailable", true],
  ])(
    "[PAGECLIENT-003|test|refused-chat-command-says-why] says a chat command was refused %s, and whether it is in doubt",
    async (code, uncertain) => {
      const { nessa, refuse } = page()
      const asks = [
        nessa.client.createThread(),
        nessa.client.sendMessage(chat, "Hello"),
        nessa.client.stopThread(chat, { executionId: chat }),
      ]
      for (const [at, asked] of asks.entries()) {
        refuse(at, { code })
        const cause = await asked.catch((error: unknown) => error)
        expect(nessa.refusal(cause)).toBe(code)
        expect(cause).toMatchObject({ uncertain })
      }
      expect(nessa.refusal(new TypeError("no"))).toBeUndefined()
      expect(nessa.refusal(undefined)).toBeUndefined()
    },
  )

  it("[PAGECLIENT-003|test|close-rejects-what-is-owed] rejects what it owes when closed, once, and sends nothing after", async () => {
    const { nessa, said, answer } = page()
    const closed = vi.fn()
    const states: string[] = []
    nessa.client.onClose(() => {
      throw new Error("observer")
    })
    nessa.client.onClose(closed)
    nessa.client.onConnectionStateChange((state) => states.push(state.status))
    const read = nessa.client.appRecords.read({ key: "a" })
    expect(nessa.client.connectionState.status).toBe("connected")
    nessa.client.close()
    nessa.client.close()
    answer(0, {})
    await expect(read).rejects.toMatchObject({ name: "NessaConnectionClosedError" })
    await expect(nessa.client.appRecords.read({ key: "a" })).rejects.toMatchObject({
      name: "NessaSessionUnavailableError",
    })
    expect(said).toHaveLength(1)
    expect(closed).toHaveBeenCalledTimes(1)
    expect(states).toEqual(["closed"])
    const late = vi.fn()
    nessa.client.onClose(late)
    expect(late).toHaveBeenCalledTimes(1)
  })

  it("[PAGECLIENT-005|test|ids-do-not-meet] takes no answer to a call the page made itself", async () => {
    const { nessa, said, hear, answer } = page()
    const read = nessa.client.appRecords.read({ key: "a" })
    expect(said[0]?.id).toMatch(/^nessa-client-/)
    for (const id of [1, "1", null]) hear({ jsonrpc: "2.0", id, result: { record: 1 } })
    hear("not a message")
    answer(0, {})
    await expect(read).resolves.toEqual({})
  })
})

describe("the calls a plugin's page has by topic", () => {
  type AnyCall = (params: unknown) => Promise<unknown>
  const failed = (call: Promise<unknown>) => call.catch((error: unknown) => error)

  it("[GROUPS-006|test|exactly-the-plugin-list] are the methods the contract gives a plugin a right to, and no others", async () => {
    const { nessa, said } = page()
    const asked = Object.values(nessa.calls)
      .flatMap((actions) => Object.values(actions) as AnyCall[])
      .map((call) => failed(call({})))
    const open = Object.entries(manifest.methods)
      .filter(([, facts]) => "right" in facts)
      .map(([method]) => method)
      .filter((method) => !Object.hasOwn(internalMethods, method))
    expect(open.length).toBeGreaterThan(50)
    expect(said.map(({ params }) => params?.method).sort()).toEqual(open.sort())
    nessa.client.close()
    await Promise.all(asked)
  })

  it("[GROUPS-006|test|wrong-plugin-call] do not compile, and are not there, when no plugin may make them", () => {
    const { nessa } = page()
    type Table = typeof pluginGroups
    type Reached = {
      [G in keyof Table]: Table[G][keyof Table[G]]
    }[keyof Table]
    expectTypeOf<keyof NessaPage["calls"]>().toEqualTypeOf<keyof Table>()
    expectTypeOf<"credential.issue" & Reached>().toEqualTypeOf<never>()
    expectTypeOf<Reached>().toExtend<keyof ProductMethods>()
    // @ts-expect-error: a plugin has no keys to give out
    expect(nessa.calls.keys).toBeUndefined()
    // @ts-expect-error: a plugin does not install plugins
    expect(nessa.calls.plugins?.install).toBeUndefined()
    expect(Object.isFrozen(nessa.calls)).toBe(true)
  })

  it("[PAGECLIENT-008|test|call-is-relayed] are one nessa/call each, answered as declared", async () => {
    const { nessa, said, answer } = page()
    const written = nessa.calls.records.set({ key: "runs/1", json: "{}" })
    expect(said).toEqual([
      {
        jsonrpc: "2.0",
        id: expect.stringMatching(/^nessa-client-/),
        method: "nessa/call",
        params: { method: "record.write", params: { key: "runs/1", json: "{}" } },
      },
    ])
    answer(0, { revision: 4 })
    await expect(written).resolves.toEqual({ revision: 4 })
    const odd = failed(nessa.calls.records.set({ key: "a", json: "1" }))
    answer(1, { revision: "four" })
    expect(await odd).toMatchObject({ name: "CallFailed", applied: "unknown" })
  })

  it("[PAGECLIENT-008|test|request-id-in-the-page] carry a request ID of their own, or the caller's", async () => {
    const { nessa, said } = page()
    const sheet = {
      projectId,
      name: "A",
      mediaType: "text/plain" as const,
      content: "x",
    }
    const asked = [
      failed(nessa.calls.artifacts.create(sheet)),
      failed(nessa.calls.artifacts.create(sheet, { requestId: "mine" })),
    ]
    const sent = said.map(({ params }) => params?.params as { requestId?: string })
    expect(sent[0]?.requestId).toMatch(/^[0-9a-f-]{36}$/)
    expect(sent[1]?.requestId).toBe("mine")
    nessa.client.close()
    await Promise.all(asked)
  })

  it("[PAGECLIENT-009|test|page-says-it-gave-up] tell the window which call was given up, and nothing once it was answered", async () => {
    const { nessa, said, answer } = page()
    const cancel = new AbortController()
    const { records } = nessa.calls
    const late = failed(records.set({ key: "a", json: "1" }, { timeoutMs: 5 }))
    const cancelled = failed(
      records.set({ key: "a", json: "1" }, { signal: cancel.signal }),
    )
    const answered = records.get({ key: "a" })
    answer(2, {})
    await answered
    cancel.abort()
    expect(await cancelled).toMatchObject({ applied: "unknown" })
    expect(await late).toMatchObject({ reason: "timed_out", applied: "unknown" })
    expect(said.slice(3)).toEqual([
      { jsonrpc: "2.0", method: "nessa/forget", params: { id: said[1]?.id } },
      { jsonrpc: "2.0", method: "nessa/forget", params: { id: said[0]?.id } },
    ])
  })

  it("[PAGECLIENT-008|test|wait-reaches-the-window] say how long they wait only when that is longer than usual", async () => {
    const { nessa, said } = page()
    const { sessions } = nessa.calls
    const asked = [
      failed(sessions.create({ conversationId: chat, channelId: projectId })),
      failed(sessions.create({ conversationId: chat })),
      failed(sessions.get({ conversationId: chat }, { timeoutMs: 5 })),
      failed(sessions.get({ conversationId: chat }, { timeoutMs: 90_000.5 })),
    ]
    expect(said.map(({ params }) => params?.atLeastMs)).toEqual([
      conversationWorkspaceTimeoutMs,
      undefined,
      undefined,
      90_001,
    ])
    expect(await asked[2]).toMatchObject({ reason: "timed_out", applied: "no" })
    nessa.client.close()
    await Promise.all(asked)
  })

  it.each([
    ["no", "no"],
    ["unknown", "unknown"],
    [undefined, "unknown"],
    ["maybe", "unknown"],
  ])(
    "[PAGECLIENT-008|test|refusal-says-applied] reject with a refusal that says whether it happened, told %s",
    async (told, applied) => {
      const { nessa, refuse } = page()
      const write = failed(nessa.calls.records.set({ key: "a", json: "1" }))
      const details = { revision: 7 }
      refuse(0, {
        code: "app_record_conflict",
        message: "Changed",
        details,
        applied: told,
      })
      const cause = await write
      expect(cause).toMatchObject({
        name: "Refusal",
        method: "record.write",
        code: "app_record_conflict",
        message: "Changed",
        details,
        applied,
      })
      expect(nessa.refusal(cause)).toBe("app_record_conflict")
    },
  )

  describe("when the plugin's session with the gateway closes", () => {
    const lost = { code: "app_session_closed", applied: "unknown" }
    const unsent = { code: "app_session_closed", applied: "no" }

    it("[PAGECLIENT-010|test|lost-read-asked-again] ask again for a read, as a new call", async () => {
      const { nessa, said, answer, refuse } = page()
      const listed = {
        records: [],
        cursor: { revision: 0, deletions: 0 },
        more: false,
        restarted: false,
      }
      const read = nessa.calls.records.list()
      refuse(0, lost)
      expect(said).toHaveLength(2)
      expect(said[1]?.params).toEqual(said[0]?.params)
      expect(said[1]?.id).not.toBe(said[0]?.id)
      answer(1, listed)
      await expect(read).resolves.toEqual(listed)
    })

    it("[PAGECLIENT-010|test|remembered-keeps-its-id] ask again for a change the gateway remembers, under its first request ID", async () => {
      const { nessa, said, refuse } = page()
      const sent = failed(
        nessa.calls.sessions.send({
          conversationId: chat,
          executionId: chat,
          text: "Hello",
          attachments: [],
          files: [],
        }),
      )
      refuse(0, lost)
      expect(said[1]?.params).toEqual(said[0]?.params)
      refuse(1, { code: "conversation_not_found", applied: "no" })
      expect(await sent).toMatchObject({ name: "Refusal", applied: "unknown" })
    })

    it("[PAGECLIENT-010|test|other-change-asked-once] do not ask again for any other change, and say it may have happened", async () => {
      const { nessa, said, refuse } = page()
      const write = failed(nessa.calls.records.set({ key: "a", json: "1" }))
      refuse(0, lost)
      const cause = await write
      expect(cause).toMatchObject({
        name: "CallFailed",
        reason: "lost",
        applied: "unknown",
      })
      expect(nessa.refusal(cause)).toBe("app_session_closed")
      expect(said).toHaveLength(1)
    })

    it("[PAGECLIENT-010|test|never-sent-fails-at-once] fail at once when the first was never sent on", async () => {
      const { nessa, said, refuse } = page()
      const read = failed(nessa.calls.records.list())
      refuse(0, unsent)
      const cause = await read
      expect(cause).toMatchObject({ reason: "not_connected", applied: "no" })
      expect(nessa.refusal(cause)).toBe("app_session_closed")
      expect(said).toHaveLength(1)
    })

    it.each([[lost], [unsent]])(
      "[PAGECLIENT-010|test|asks-end] stop after three, also told %o",
      async (told) => {
        const { nessa, said, refuse } = page()
        const read = failed(nessa.calls.records.list())
        refuse(0, lost)
        refuse(1, told)
        refuse(2, told)
        expect(await read).toMatchObject({ reason: "lost", applied: "no" })
        expect(said).toHaveLength(3)
      },
    )
  })

  it("[PAGECLIENT-008|test|close-ends-the-calls] end when the page's client is closed, and make no call after", async () => {
    const { nessa, said, answer } = page()
    const read = failed(nessa.calls.records.get({ key: "a" }))
    const write = failed(nessa.calls.records.set({ key: "a", json: "1" }))
    nessa.client.close()
    answer(0, {})
    expect(await read).toMatchObject({ name: "CallFailed", applied: "no" })
    expect(await write).toMatchObject({ name: "CallFailed", applied: "unknown" })
    expect(await failed(nessa.calls.records.list())).toMatchObject({
      reason: "not_connected",
      applied: "no",
    })
    expect(said.filter(({ method }) => method === "nessa/call")).toHaveLength(2)
  })
})

lastingConnectionContract("The page's connection", () => {
  let hear: (message: unknown) => void = () => {}
  const connection = new PageSession(
    new PageLink({
      post: () => {},
      listen: (handler) => {
        hear = handler
      },
    }),
  )
  return {
    connection,
    close: () => connection.close(),
    answer: (id, result) => hear({ jsonrpc: "2.0", id, result }),
  }
})

describe("what the window tells a plugin's page", () => {
  it("[PAGECLIENT-004|test|silent-until-asked] says it listens once, when something first subscribes", () => {
    const { nessa, said } = page()
    nessa.onTheme(() => {})
    expect(said).toEqual([])
    nessa.onContext(() => {})
    nessa.onCommand(() => {})
    nessa.onContext(() => {})
    expect(said).toEqual([{ jsonrpc: "2.0", method: "nessa/ready" }])
  })

  it("[PAGECLIENT-004|test|context-to-late-subscriber] gives the latest context to each subscriber until it leaves", () => {
    const { nessa, tell } = page()
    const first = vi.fn()
    const leave = nessa.onContext(first)
    expect(nessa.context).toBeUndefined()
    tell("nessa/app-context", { view: "main", place: "pane" })
    tell("nessa/app-context", context)
    expect(first.mock.calls).toEqual([[{ view: "main", place: "pane" }], [context]])
    const late = vi.fn()
    nessa.onContext(late)
    expect(late.mock.calls).toEqual([[context]])
    leave()
    tell("nessa/app-context", { ...context, projectId: "default" })
    expect(first).toHaveBeenCalledTimes(2)
    expect(nessa.context?.projectId).toBe("default")
  })

  it("[PAGECLIENT-004|test|command-kept-for-first-hearer] keeps the last command until something hears commands", () => {
    const { nessa, tell } = page()
    nessa.onContext(() => {})
    tell("nessa/command", { ...command, id: "older" })
    tell("nessa/command", command)
    const first = vi.fn()
    const second = vi.fn()
    nessa.onCommand(first)
    nessa.onCommand(second)
    expect(first.mock.calls).toEqual([[command]])
    expect(second).not.toHaveBeenCalled()
    tell("nessa/command", command)
    expect(first).toHaveBeenCalledTimes(2)
    expect(second).toHaveBeenCalledTimes(1)
  })

  it("[PAGECLIENT-005|test|ids-do-not-meet] keeps no command for a page that listens by itself", () => {
    const { nessa, tell } = page()
    tell("nessa/command", command)
    const heard = vi.fn()
    nessa.onCommand(heard)
    expect(heard).not.toHaveBeenCalled()
  })

  it("asks the window to open a reference, and rejects with why it did not", async () => {
    const { nessa, said, answer, refuse } = page()
    const reference = { kind: "chat", conversationId: chat } as const
    const opened = nessa.open(reference, { opens: "beside" })
    expect(said[0]).toMatchObject({
      method: "nessa/open",
      params: { ...reference, opens: "beside" },
    })
    answer(0, {})
    await expect(opened).resolves.toBeUndefined()
    const refused = nessa.open(reference)
    expect(said[1]?.params).toEqual(reference)
    refuse(1, { code: "not_focused" })
    await expect(refused).rejects.toMatchObject({ code: "not_focused" })
  })

  it("[PAGECLIENT-006|test|tokens-follow-theme] wears each host context, and says a theme only when it changed", () => {
    const { nessa, tell, wear } = page()
    const themes = vi.fn()
    nessa.onTheme(themes)
    const light = { theme: "light", tokens: { "--border": "red" } }
    const dark = { theme: "dark", tokens: { "--border": "blue" } }
    tell("nessa/host-context", light)
    expect(themes).not.toHaveBeenCalled()
    tell("nessa/host-context", dark)
    expect(wear.mock.calls).toEqual([[light], [dark]])
    expect(themes.mock.calls).toEqual([["dark"]])
    expect(nessa.theme).toBe("dark")
  })
})
