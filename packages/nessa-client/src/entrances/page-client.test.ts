import { describe, expect, expectTypeOf, it, vi } from "vitest"
import peopleManifest from "../../../../protocol/product/areas/people/manifest.json"
import machinesManifest from "../../../../protocol/product/areas/machines/manifest.json"
import sessionsManifest from "../../../../protocol/product/areas/sessions/manifest.json"
import workManifest from "../../../../protocol/product/areas/work/manifest.json"
import cloudManifest from "../../../../protocol/product/areas/cloud/manifest.json"
import deskManifest from "../../../../protocol/product/areas/desk/manifest.json"
import servicesManifest from "../../../../protocol/product/areas/services/manifest.json"
import apisManifest from "../../../../protocol/product/areas/apis/manifest.json"
import databasesManifest from "../../../../protocol/product/areas/databases/manifest.json"
import type { NessaPage } from "../presentation/nessa-page.js"

const manifest = {
  methods: {
    ...peopleManifest.methods,
    ...machinesManifest.methods,
    ...sessionsManifest.methods,
    ...workManifest.methods,
    ...cloudManifest.methods,
    ...deskManifest.methods,
    ...servicesManifest.methods,
    ...apisManifest.methods,
    ...databasesManifest.methods,
  },
}
import { PageLink } from "../application/page-link.js"
import { PageSession } from "../application/page-session.js"
import type { pluginGroups } from "../generated/product-groups.js"
import type { ProductMethods } from "../generated/product-methods.js"
import { lastingConnectionContract } from "../ports/testing/connection-contract.js"
import { conversationWorkspaceTimeoutMs } from "../domain/method-waits.js"
import type { Following } from "../application/following.js"
import { Refusal } from "../application/call-errors.js"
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

const failed = (call: Promise<unknown>) => call.catch((error: unknown) => error)

const projectId = "ch_abcdefgh27"
const chat = "0b7f0f0e-3c3e-4b8e-9d5a-3f1f0a1b2c3d"
const context = { view: "main", place: "pane", projectId }
const command = { id: "start", reference: { kind: "session", sessionId: chat } }

describe("a call from a plugin's page", () => {
  it("[PAGECLIENT-002|test|call-is-relayed] is one nessa/call, answered with what the gateway answered", async () => {
    const { nessa, said, answer } = page()
    const written = nessa.client.records.set({ key: "runs/1", json: "{}" })
    expect(said).toEqual([
      {
        jsonrpc: "2.0",
        id: expect.any(String),
        method: "nessa/call",
        params: { method: "records.set", params: { key: "runs/1", json: "{}" } },
      },
    ])
    answer(0, { revision: 4 })
    await expect(written).resolves.toEqual({ revision: 4 })
  })

  it.each([
    ["records.list", (nessa) => nessa.client.records.list()],
    ["records.get", (nessa) => nessa.client.records.get({ key: "a" })],
    ["records.delete", (nessa) => nessa.client.records.delete({ key: "a" })],
    [
      "artifacts.create",
      (nessa) =>
        nessa.client.artifacts.create({
          projectId,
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
      refuse(0, { code: "not_allowed" })
      await expect(asked).rejects.toMatchObject({ code: "not_allowed" })
    },
  )

  it("[PAGECLIENT-002|test|params-as-json] drops what JSON drops", () => {
    const { nessa, said } = page()
    void nessa.client.issues.list({ projectId, status: undefined })
    expect(said[0]?.params).toStrictEqual({
      method: "issues.list",
      params: { projectId },
    })
  })

  const ticket = "a".repeat(64)
  const held = { digest: `sha256:${"b".repeat(64)}`, mediaType: "text/markdown" }

  it("[PAGECLIENT-007|test|uploads-in-pieces] sends an upload over its session, one piece after another", async () => {
    const { nessa, said, answer } = page()
    const bytes = new Uint8Array(32_768 + 3).fill(7)
    const kept = nessa.client.files.upload({
      ticket,
      mediaType: held.mediaType,
      bytes: new Blob([bytes]),
    })
    await vi.waitFor(() => expect(said).toHaveLength(1))
    expect(said[0]?.params).toMatchObject({
      method: "attachments.writeUpload",
      params: { ticket, offset: 0, last: false },
    })
    answer(0, { received: 32_768, digest: null, mediaType: null, size: null })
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
    const upload = nessa.client.files.upload({
      ticket,
      mediaType: held.mediaType,
      bytes: new Blob([new Uint8Array(40_000)]),
    })
    await vi.waitFor(() => expect(said).toHaveLength(1))
    answer(0, { received: 5, digest: null, mediaType: null, size: null })
    await expect(upload).rejects.toMatchObject({
      reason: "unreadable",
      applied: "unknown",
    })
    expect(said).toHaveLength(1)
  })

  it.each([
    ["upload_ticket_invalid", "ticket_invalid"],
    ["upload_failed", "upload_unresolved"],
    ["unavailable", "storage_unavailable"],
    ["busy", "busy"],
  ])("[PAGECLIENT-007|test|upload-refusal-named] names %s as %s", async (sent, named) => {
    const { nessa, said, refuse } = page()
    const upload = nessa.client.files.upload({
      ticket,
      mediaType: held.mediaType,
      bytes: new Blob(["x"]),
    })
    await vi.waitFor(() => expect(said).toHaveLength(1))
    refuse(0, { code: sent, applied: "no" })
    const cause = await upload.catch((error: unknown) => error)
    expect(cause).toBeInstanceOf(Refusal)
    expect(cause).toMatchObject({ code: named, applied: "no" })
  })

  it("[PAGECLIENT-007|test|uploads-in-pieces] is unknown when the gateway does not say whether it kept anything", async () => {
    const { nessa, said, refuse } = page()
    const upload = nessa.client.files.upload({
      ticket,
      mediaType: held.mediaType,
      bytes: new Blob(["x"]),
    })
    await vi.waitFor(() => expect(said).toHaveLength(1))
    refuse(0, { code: "upload_failed" })
    await expect(upload).rejects.toMatchObject({ applied: "unknown" })
  })

  it("[PAGECLIENT-007|test|upload-refusal-named] says of a refused last piece only what the gateway said", async () => {
    const { nessa, said, answer, refuse } = page()
    const upload = nessa.client.files.upload({
      ticket,
      mediaType: held.mediaType,
      bytes: new Blob([new Uint8Array(40_000)]),
    })
    await vi.waitFor(() => expect(said).toHaveLength(1))
    answer(0, { received: 32_768, digest: null, mediaType: null, size: null })
    await vi.waitFor(() => expect(said).toHaveLength(2))
    refuse(1, { code: "upload_failed", applied: "unknown" })
    await expect(upload).rejects.toMatchObject({
      code: "upload_unresolved",
      applied: "unknown",
    })
  })

  it("[PAGECLIENT-007|test|uploads-in-pieces] lets the window forget the piece when the upload is given up", async () => {
    const { nessa, said } = page()
    const giveUp = new AbortController()
    const upload = nessa.client.files.upload(
      { ticket, mediaType: held.mediaType, bytes: new Blob(["x"]) },
      { signal: giveUp.signal },
    )
    await vi.waitFor(() => expect(said).toHaveLength(1))
    giveUp.abort()
    await expect(upload).rejects.toMatchObject({
      reason: "cancelled",
      applied: "unknown",
    })
    expect(said[1]?.method).toBe("nessa/forget")
  })

  it("[PAGECLIENT-007|test|reads-back-checked] reads a file in ranges, and hands over only the one named", async () => {
    const bytes = new Uint8Array(32_768 + 3).fill(7)
    const hash = new Uint8Array(await crypto.subtle.digest("SHA-256", bytes))
    const hex = Array.from(hash, (byte) => byte.toString(16).padStart(2, "0")).join("")
    const file = { sessionId: chat, mediaType: held.mediaType, size: bytes.length }
    const ranges = [bytes.slice(0, 32_768), bytes.slice(32_768)]
    const readAs = async (digest: string) => {
      const { nessa, said, answer } = page()
      const read = nessa.client.files.read({ ...file, digest })
      for (const [at, range] of ranges.entries()) {
        await vi.waitFor(() => expect(said).toHaveLength(at + 1))
        const offset = at * 32_768
        expect(said[at]?.params).toMatchObject({
          method: "artifacts.read",
          params: { ...file, digest, offset },
        })
        answer(at, { offset, data: btoa(String.fromCharCode(...range)) })
      }
      return read
    }
    const whole = await readAs(`sha256:${hex}`)
    expect(new Uint8Array(await whole.arrayBuffer())).toEqual(bytes)
    await expect(readAs(held.digest)).rejects.toMatchObject({ reason: "unreadable" })
  })

  it.each(["not_allowed", "app_session_closed", "too_many_requests"])(
    "[PAGECLIENT-007|test|upload-refusal-named] keeps the window's own %s readable",
    async (code) => {
      const { nessa, said, refuse } = page()
      const upload = nessa.client.files.upload({
        ticket,
        mediaType: held.mediaType,
        bytes: new Blob(["x"]),
      })
      await vi.waitFor(() => expect(said).toHaveLength(1))
      refuse(0, { code, applied: "no" })
      const cause = await upload.catch((error: unknown) => error)
      expect(cause).toMatchObject({ method: "attachments.writeUpload", applied: "no" })
      expect(nessa.refusal(cause)).toBe(code)
    },
  )

  it("[PAGECLIENT-003|test|refusal-keeps-code-and-details] rejects with the gateway's code, message and details", async () => {
    const { nessa, refuse } = page()
    const write = nessa.client.records.set({ key: "a", json: "1", ifRevision: 1 })
    refuse(0, {
      code: "revision_moved",
      message: "It changed",
      details: { revision: 7 },
    })
    const cause = await write.catch((error: unknown) => error)
    expect(cause).toBeInstanceOf(Refusal)
    expect(cause).toMatchObject({
      code: "revision_moved",
      message: "It changed",
      details: { revision: 7 },
    })
  })

  it("[PAGECLIENT-003|test|refusal-keeps-code-and-details] says the code when no message came, and unavailable when no code did", async () => {
    const { nessa, refuse } = page()
    const refused = nessa.client.records.get({ key: "a" })
    refuse(0, { code: "app_unavailable" })
    await expect(refused).rejects.toMatchObject({
      code: "app_unavailable",
      message: "app_unavailable",
    })
    const odd = nessa.client.records.get({ key: "a" })
    refuse(1, undefined)
    await expect(odd).rejects.toMatchObject({ code: "unavailable" })
  })

  it.each([
    ["not_allowed", "no"],
    ["too_many_requests", "no"],
    ["request_too_large", "no"],
    ["app_unavailable", "unknown"],
  ])(
    "[PAGECLIENT-003|test|refused-chat-command-says-why] says a chat command was refused %s, and whether it may have happened",
    async (code, applied) => {
      const { nessa, refuse } = page()
      const { sessions } = nessa.client
      const asks = [
        sessions.create({ sessionId: chat }),
        sessions.send({
          sessionId: chat,
          turnId: chat,
          text: "Hello",
          attachments: [],
          files: [],
        }),
        sessions.stopTurn({ sessionId: chat, turnId: chat }),
      ]
      for (const [at, asked] of asks.entries()) {
        refuse(at, { code, applied })
        const cause = await failed(asked)
        expect(nessa.refusal(cause)).toBe(code)
        expect(cause).toMatchObject({ name: "Refusal", applied })
      }
      expect(nessa.refusal(new TypeError("no"))).toBeUndefined()
      expect(nessa.refusal(undefined)).toBeUndefined()
    },
  )

  it("[PAGECLIENT-005|test|ids-do-not-meet] takes no answer to a call the page made itself", async () => {
    const { nessa, said, hear, answer } = page()
    const read = nessa.client.records.get({ key: "a" })
    expect(said[0]?.id).toMatch(/^nessa-client-/)
    for (const id of [1, "1", null]) hear({ jsonrpc: "2.0", id, result: { record: 1 } })
    hear("not a message")
    answer(0, {})
    await expect(read).resolves.toEqual({})
  })
})

describe("the calls a plugin's page has by topic", () => {
  type AnyCall = (params: unknown) => Promise<unknown>

  it("[GROUPS-006|test|exactly-the-plugin-list] are the methods the contract gives a plugin a right to or gives every caller, and no others", async () => {
    const { nessa, said } = page()
    const { live: _live, ...groups } = nessa.client
    Object.values(groups)
      .flatMap((actions) => Object.values(actions) as AnyCall[])
      .map((call) => call({}) as Promise<unknown> | Following<unknown>)
      .forEach((asked) => void failed("next" in asked ? asked.next() : asked))
    const open = Object.entries(manifest.methods)
      .filter(([, facts]) => "right" in facts || "everyCaller" in facts)
      .map(([method]) => method)
    expect(open.length).toBeGreaterThan(50)
    const reached = new Set(said.map(({ params }) => params?.method))
    expect([...reached].sort()).toEqual(open.sort())
  })

  it("[GROUPS-006|test|wrong-plugin-call] do not compile, and are not there, when no plugin may make them", () => {
    const { nessa } = page()
    type Table = typeof pluginGroups
    type Reached = {
      [G in keyof Table]: Table[G][keyof Table[G]]
    }[keyof Table]
    expectTypeOf<keyof NessaPage["client"]>().toEqualTypeOf<
      keyof Table | "files" | "live"
    >()
    expectTypeOf<"credentials.issue" & Reached>().toEqualTypeOf<never>()
    expectTypeOf<Reached>().toExtend<keyof ProductMethods>()
    // @ts-expect-error: a plugin has no keys to give out
    expect(nessa.client.keys).toBeUndefined()
    // @ts-expect-error: a plugin does not install plugins
    expect(nessa.client.plugins?.install).toBeUndefined()
    expect(Object.isFrozen(nessa.client)).toBe(true)
  })

  it("[PAGECLIENT-008|test|call-is-relayed] are one nessa/call each, answered as declared", async () => {
    const { nessa, said, answer } = page()
    const written = nessa.client.records.set({ key: "runs/1", json: "{}" })
    expect(said).toEqual([
      {
        jsonrpc: "2.0",
        id: expect.stringMatching(/^nessa-client-/),
        method: "nessa/call",
        params: { method: "records.set", params: { key: "runs/1", json: "{}" } },
      },
    ])
    answer(0, { revision: 4 })
    await expect(written).resolves.toEqual({ revision: 4 })
    const odd = failed(nessa.client.records.set({ key: "a", json: "1" }))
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
    void nessa.client.artifacts.create(sheet)
    void nessa.client.artifacts.create(sheet, { requestId: "mine" })
    const sent = said.map(({ params }) => params?.params as { requestId?: string })
    expect(sent[0]?.requestId).toMatch(/^[0-9a-f-]{36}$/)
    expect(sent[1]?.requestId).toBe("mine")
  })

  it("[PAGECLIENT-009|test|page-says-it-gave-up] tell the window which call was given up, and nothing once it was answered", async () => {
    const { nessa, said, answer } = page()
    const cancel = new AbortController()
    const { records } = nessa.client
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
    const { sessions } = nessa.client
    const asked = [
      failed(sessions.create({ sessionId: chat, projectId: projectId })),
      failed(sessions.create({ sessionId: chat })),
      failed(sessions.get({ sessionId: chat }, { timeoutMs: 5 })),
      failed(sessions.get({ sessionId: chat }, { timeoutMs: 90_000.5 })),
    ]
    expect(said.map(({ params }) => params?.atLeastMs)).toEqual([
      conversationWorkspaceTimeoutMs,
      conversationWorkspaceTimeoutMs,
      undefined,
      90_001,
    ])
    expect(await asked[2]).toMatchObject({ reason: "timed_out", applied: "no" })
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
      const write = failed(nessa.client.records.set({ key: "a", json: "1" }))
      const details = { revision: 7 }
      refuse(0, {
        code: "revision_moved",
        message: "Changed",
        details,
        applied: told,
      })
      const cause = await write
      expect(cause).toMatchObject({
        name: "Refusal",
        method: "records.set",
        code: "revision_moved",
        message: "Changed",
        details,
        applied,
      })
      expect(nessa.refusal(cause)).toBe("revision_moved")
    },
  )

  describe("when the plugin's session with the gateway closes", () => {
    const lost = { code: "app_session_closed", applied: "unknown" }
    const unsent = { code: "app_session_closed", applied: "no" }

    it("[PAGECLIENT-010|test|lost-read-asked-again] ask again for a read, as a new call", async () => {
      const { nessa, said, answer, refuse } = page()
      const listed = {
        items: [],
        place: { revision: 0, deletions: 0 },
        more: false,
        restarted: false,
      }
      const read = nessa.client.records.list()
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
        nessa.client.sessions.send({
          sessionId: chat,
          turnId: chat,
          text: "Hello",
          attachments: [],
          files: [],
        }),
      )
      refuse(0, lost)
      expect(said[1]?.params).toEqual(said[0]?.params)
      refuse(1, { code: "session_not_found", applied: "no" })
      expect(await sent).toMatchObject({ name: "Refusal", applied: "unknown" })
    })

    it("[PAGECLIENT-010|test|other-change-asked-once] do not ask again for any other change, and say it may have happened", async () => {
      const { nessa, said, refuse } = page()
      const write = failed(nessa.client.records.set({ key: "a", json: "1" }))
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
      const read = failed(nessa.client.records.list())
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
        const read = failed(nessa.client.records.list())
        refuse(0, lost)
        refuse(1, told)
        refuse(2, told)
        expect(await read).toMatchObject({ reason: "lost", applied: "no" })
        expect(said).toHaveLength(3)
      },
    )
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
    const reference = { kind: "session", sessionId: chat } as const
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

  it("[APPPICK-001|test|told-the-choice] asks the person for a folder and is told what they chose", async () => {
    const { nessa, said, answer, refuse } = page()
    const chosen = nessa.pick({ kind: "folder", asks: "Where is the code?" })
    expect(said[0]).toMatchObject({
      method: "nessa/pick",
      params: { kind: "folder", asks: "Where is the code?" },
    })
    const picked = { machine: "local", machineName: "This Mac", path: "/code" }
    answer(0, { picked })
    await expect(chosen).resolves.toEqual(picked)
    const closed = nessa.pick({ kind: "model" })
    answer(1, { picked: null })
    await expect(closed).resolves.toBeNull()
    const refused = nessa.pick({ kind: "model" })
    refuse(2, { code: "app_pick_needs_press" })
    await expect(refused).rejects.toMatchObject({ code: "app_pick_needs_press" })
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

describe("what a plugin's page follows (PAGECLIENT-011)", () => {
  const record = { key: "todo/a", json: "1", revision: 3 }
  const told = (ended: boolean, payload: object) => ({
    jsonrpc: "2.0",
    method: "nessa/follow",
    params: { ended, payload },
  })
  const calls = (said: readonly { method?: string; params?: unknown }[]) =>
    said.filter(({ method }) => method === "nessa/call").map(({ params }) => params)

  it("[PAGECLIENT-011|test|same-follow-in-a-page] follows over its window as any client follows its gateway", async () => {
    const { nessa, said, answer, hear } = page()
    const states: string[] = []
    const following = nessa.client.records.follow(
      { prefix: "todo/" },
      { onState: (state) => states.push(state) },
    )
    const first = following.next()
    expect(calls(said)).toEqual([
      { method: "records.follow", params: { prefix: "todo/", followId: "f1" } },
    ])
    answer(0, {})
    hear(told(false, { followId: "f1", whole: true, place: "3", change: record }))
    await expect(first).resolves.toEqual({
      done: false,
      value: { start: true, changes: [record], more: false, place: "3" },
    })
    const nothingNew = following.next()
    hear(told(false, { followId: "other", change: record }))
    expect(said.filter(({ method }) => method === "nessa/follow-heard")).toHaveLength(2)
    await vi.waitFor(() => expect(states).toContain("live"))
    await following.return()
    await expect(nothingNew).resolves.toMatchObject({ done: true })
    expect(calls(said).at(-1)).toEqual({
      method: "follows.stop",
      params: { followId: "f1" },
    })
  })

  it("[PAGECLIENT-011|test|asks-again-from-its-place] asks again from the last place after its window ended it", async () => {
    vi.useFakeTimers()
    try {
      const { nessa, said, answer, hear } = page()
      const following = nessa.client.records.follow()
      const first = following.next()
      answer(0, {})
      hear(told(false, { followId: "f1", whole: true, place: "3", change: record }))
      await first
      hear(told(true, { followId: "f1", again: true }))
      const next = following.next()
      await vi.waitFor(() => expect(calls(said)).toHaveLength(2))
      expect(calls(said)[1]).toEqual({
        method: "records.follow",
        params: { followId: "f2", after: "3" },
      })
      hear(told(true, { followId: "f2", again: false, refusal: { code: "not_allowed" } }))
      await expect(next).rejects.toMatchObject({ code: "not_allowed", applied: "no" })
    } finally {
      vi.useRealTimers()
    }
  })
})

describe("a live feed on a plugin's page", () => {
  const liveSaid = (said: readonly Said[]) =>
    said.filter(({ method }) => method === "nessa/live").map(({ params }) => params)

  it("[FEED-008|test|page-reads] is asked of the window, and each packet is taken once the page is done with it", async () => {
    const { nessa, said, tell } = page()
    const got: number[][] = []
    const ends: string[] = []
    nessa.client.live.open("secret", {
      packet: (packet) => void got.push([...packet]),
      ended: (why) => void ends.push(why),
    })
    const [opened] = liveSaid(said)
    const feed = opened?.feed
    expect(opened).toEqual({ type: "open", feed: expect.any(String), ticket: "secret" })
    tell("nessa/live", { type: "packet", feed: "another", packet: Uint8Array.of(9) })
    tell("nessa/live", { type: "packet", feed, packet: Uint8Array.of(1, 2) })
    await vi.waitFor(() => expect(liveSaid(said)).toHaveLength(2))
    expect(liveSaid(said)[1]).toEqual({ type: "took", feed })
    tell("nessa/live", { type: "ended", feed, why: "ended" })
    await vi.waitFor(() => expect(ends).toEqual(["ended"]))
    expect(got).toEqual([[1, 2]])
  })

  it("[FEED-008|test|page-leaves] is closed in the window when the page closes it", () => {
    const { nessa, said } = page()
    const feed = nessa.client.live.open("secret", { packet: () => {} })
    feed.close()
    feed.close()
    expect(liveSaid(said).map((each) => each?.type)).toEqual(["open", "close"])
  })
})
