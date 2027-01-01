import { describe, expect, it, vi } from "vitest"
import {
  NessaConnectionClosedError,
  NessaRequestTooLargeError,
  NessaRpcError,
  NessaSessionUnavailableError,
  type AppFollowTold,
  type ConnectionState,
  type LiveFeedReader,
  type LiveFeeds,
} from "@nessa/client/internal"
import {
  appSessions,
  AppSessionClosed,
  type AppSessionClient,
  type AppSessions,
} from "./app-sessions"
import { pendingLimit } from "../../widgets/app/application/bridge"
import { retainedBytesLimit, type PickAnswer } from "../model/frame-bridge"
import { frameBridge, isFollow, pressLastsMs, type After } from "./frame-bridge-driver"
import { pickedCommands } from "./picked-commands"

const shown = { view: "main", place: "pane" } as const

const SECRET = "app-secret-never-posted"

const staysConnected = {
  connectionState: { status: "connected" },
  onConnectionStateChange: () => () => {},
} as const

function world(issue?: () => Promise<{ credential: string }>) {
  const clients: {
    credential: string
    closed: boolean
    close: (error: Error) => void
    turn: (state: ConnectionState) => void
    tell: (told: AppFollowTold) => void
    calls: [string, unknown][]
  }[] = []
  let issued = 0
  const issueCredential = vi.fn(
    issue ??
      (async (): Promise<{ credential: string }> => {
        issued += 1
        return { credential: `${SECRET}-${issued}` }
      }),
  )
  const connect = vi.fn(async (credential: string): Promise<AppSessionClient> => {
    const handlers: ((error: Error) => void)[] = []
    const observers: ((state: ConnectionState) => void)[] = []
    const followers: ((told: AppFollowTold) => void)[] = []
    let connectionState: ConnectionState = { status: "connected" }
    const record = {
      credential,
      closed: false,
      close: (error: Error) => handlers.forEach((handler) => handler(error)),
      turn: (state: ConnectionState) => {
        connectionState = state
        observers.forEach((observer) => observer(state))
      },
      tell: (told: AppFollowTold) => followers.forEach((follower) => follower(told)),
      calls: [] as [string, unknown][],
    }
    clients.push(record)
    return {
      get connectionState() {
        return connectionState
      },
      onConnectionStateChange: (observer) => {
        observers.push(observer)
        return () => {}
      },
      live: noFeeds,
      appRelay: {
        onFollowTold: (follower) => {
          followers.push(follower)
          return () => {}
        },
        call: async (method, params) => {
          record.calls.push([method, params])
          return { method, credentialSeen: false }
        },
      },
      onClose: (handler) => {
        handlers.push(handler)
        return () => {}
      },
      close: () => {
        record.closed = true
      },
    }
  })
  const sessions = appSessions({
    gateway: {
      issueCredential: issueCredential as unknown as Parameters<
        typeof appSessions
      >[0]["gateway"]["issueCredential"],
    },
    connect,
    requestId: () => crypto.randomUUID(),
  })
  return { sessions, issueCredential, connect, clients }
}

const noFeeds: LiveFeeds = {
  open: () => {
    throw new Error("no feed was expected")
  },
}

const noTabs = {
  open: () => {},
  refused: () => {},
  ended: () => {},
  dropped: () => {},
  inFront: () => true,
}

function frame(sessions: AppSessions, holder: string) {
  const posted: unknown[] = []
  const bridge = frameBridge("student-workspace", shown, sessions, holder, noTabs)
  bridge.opened((message) => posted.push(message))
  return { bridge, posted }
}

const settle = () => new Promise((resolve) => setTimeout(resolve, 0))

describe("the frame bridge, driven (PLUGIN-003, PLUGIN-015)", () => {
  it("[APPREF-001|test|gateway-admits-before-the-window-shows] asks on the app's session before the window shows a reference", async () => {
    const { sessions, clients } = world()
    const { bridge, posted } = frame(sessions, "a")
    const reference = { kind: "session", sessionId: "c1" }
    const shows: number[] = []
    const show = (id: number, code?: string) =>
      bridge.open(id, reference, () => {
        shows.push(id)
        return code
      })
    show(1)
    expect(shows).toEqual([])
    await settle()
    expect(clients[0]?.calls).toEqual([["window.show", reference]])
    expect(posted).toEqual([{ jsonrpc: "2.0", id: 1, result: {} }])
    show(2, "not_focused")
    await settle()
    expect(posted.at(-1)).toMatchObject({ id: 2, error: { message: "not_focused" } })
    expect(shows).toEqual([1, 2])
    bridge.heard({ id: 3, method: "window.show", params: { ...reference } })
    await settle()
    expect(shows).toEqual([1, 2])
    show(4)
    bridge.left()
    await settle()
    expect(shows).toEqual([1, 2])
  })

  it("[APPREF-001|test|gateway-admits-before-the-window-shows] shows nothing the gateway refuses", async () => {
    const show = vi.fn()
    const posted: unknown[] = []
    const bridge = frameBridge(
      "notes",
      shown,
      {
        want: (_app, _holder, tell) => tell({ type: "sessionOpened" }),
        release: () => false,
        openFeed: () => ({ close: () => {} }),
        call: () => Promise.reject(new NessaRpcError("not_found", "", undefined)),
      },
      "a",
      noTabs,
    )
    bridge.opened((message) => posted.push(message))
    bridge.open(1, { kind: "session", sessionId: "c1" }, show)
    await settle()
    expect(posted).toMatchObject([{ id: 1, error: { message: "not_found" } }])
    expect(show).not.toHaveBeenCalled()
  })

  it("issues the app's credential, relays the call on the app's session, and posts the answer", async () => {
    const { sessions, issueCredential, clients } = world()
    const { bridge, posted } = frame(sessions, "a")
    bridge.heard({ id: 1, method: "issues.create", params: { title: "Help" } })
    await settle()
    expect(issueCredential).toHaveBeenCalledTimes(1)
    expect(clients[0]?.calls).toEqual([["issues.create", { title: "Help" }]])
    expect(posted).toEqual([
      {
        jsonrpc: "2.0",
        id: 1,
        result: { method: "issues.create", credentialSeen: false },
      },
    ])
    expect(JSON.stringify(posted)).not.toContain(SECRET)
  })

  it("[PAGECLIENT-003|test|all-off-is-not-allowed] tells a page whose every permission is off that it is not allowed, and opens once one is on", async () => {
    let on = false
    const { sessions } = world(async () => {
      if (!on) throw new NessaRpcError("plugin_requests_nothing", "nothing is on")
      return { credential: SECRET }
    })
    const { bridge, posted } = frame(sessions, "a")
    bridge.heard({ id: 1, method: "messages.getAccess", params: {} })
    await settle()
    expect(JSON.stringify(posted)).toContain('"not_allowed"')
    on = true
    bridge.heard({ id: 2, method: "messages.getAccess", params: {} })
    await settle()
    expect(posted[1]).toMatchObject({ id: 2, result: { method: "messages.getAccess" } })
  })

  it("shares one credential between two frames of the same app", async () => {
    const { sessions, issueCredential, clients } = world()
    const one = frame(sessions, "a")
    const two = frame(sessions, "b")
    one.bridge.heard({ id: 1, method: "issues.list", params: {} })
    two.bridge.heard({ id: 1, method: "issues.list", params: {} })
    await settle()
    expect(issueCredential).toHaveBeenCalledTimes(1)
    expect(clients).toHaveLength(1)
    expect(one.posted).toHaveLength(1)
    expect(two.posted).toHaveLength(1)
    one.bridge.end()
    expect(clients[0]?.closed).toBe(false)
    two.bridge.end()
    expect(clients[0]?.closed).toBe(true)
  })

  it("answers a superseded session's calls as closed and opens again on the next call", async () => {
    const { sessions, issueCredential, clients } = world()
    const { bridge, posted } = frame(sessions, "a")
    bridge.heard({ id: 1, method: "issues.list", params: {} })
    await settle()
    clients[0]?.close(new Error("credential revoked"))
    bridge.heard({ id: 2, method: "issues.list", params: {} })
    await settle()
    expect(issueCredential).toHaveBeenCalledTimes(2)
    expect(posted).toHaveLength(2)
  })

  it("[PAGECLIENT-009|test|given-up-is-not-sent] sends no call the page gave up while the session opened, and answers one that was sent", async () => {
    const { sessions, clients } = world()
    const { bridge, posted } = frame(sessions, "a")
    bridge.heard({ id: 1, method: "issues.create", params: { title: "Late" } })
    bridge.heard({ id: 2, method: "issues.list", params: {} })
    bridge.forgotten(1)
    await settle()
    expect(clients[0]?.calls).toEqual([["issues.list", {}]])
    expect(posted).toMatchObject([{ id: 2 }])
    bridge.heard({ id: 3, method: "issues.list", params: {} })
    bridge.forgotten(3)
    await settle()
    expect(posted).toMatchObject([{ id: 2 }, { id: 3 }])
  })

  it("never answers a document that has gone", async () => {
    const { sessions } = world()
    const { bridge, posted } = frame(sessions, "a")
    bridge.heard({ id: 1, method: "issues.list", params: {} })
    bridge.left()
    bridge.opened((message) => posted.push(message))
    await settle()
    expect(posted).toEqual([])
  })

  it("answers app_unavailable when the app is no longer installed", async () => {
    const { sessions, clients } = world(async () => {
      throw new NessaRpcError("plugin_not_installed", "gone")
    })
    const { bridge, posted } = frame(sessions, "a")
    bridge.heard({ id: 7, method: "issues.create", params: {} })
    await settle()
    expect(clients).toHaveLength(0)
    expect(posted).toEqual([
      {
        jsonrpc: "2.0",
        id: 7,
        error: {
          code: -32000,
          message: "app_unavailable",
          data: { code: "app_unavailable", applied: "no" },
        },
      },
    ])
  })

  it("posts the gateway's refusal as the page's error", async () => {
    const refusing = appSessions({
      gateway: { issueCredential: async () => ({ credential: "x" }) as never },
      connect: async () => ({
        live: noFeeds,
        appRelay: {
          onFollowTold: () => () => {},
          call: async () => {
            throw new NessaRpcError("not_allowed", "no")
          },
        },
        ...staysConnected,
        onClose: () => () => {},
        close: () => {},
      }),
      requestId: () => "r",
    })
    const refused = frameBridge("student-workspace", shown, refusing, "b", noTabs)
    const answers: unknown[] = []
    refused.opened((message) => answers.push(message))
    refused.heard({ id: "x", method: "issues.create", params: { startLead: {} } })
    await settle()
    expect(answers).toEqual([
      {
        jsonrpc: "2.0",
        id: "x",
        error: {
          code: -32000,
          message: "not_allowed",
          data: { code: "not_allowed", message: "no", applied: "unknown" },
        },
      },
    ])
  })
})

describe("what a page's client needs of the bridge", () => {
  const answering = (call: AppSessions["call"]) => {
    const posted: unknown[] = []
    const bridge = frameBridge(
      "notes",
      shown,
      {
        want: (_app, _holder, tell) => tell({ type: "sessionOpened" }),
        release: () => false,
        openFeed: () => ({ close: () => {} }),
        call,
      },
      "a",
      noTabs,
    )
    bridge.opened((message) => posted.push(message))
    return { bridge, posted }
  }

  it("[PAGECLIENT-002|test|wait-reaches-the-session] hands the session the wait the page asked for, also for a call that waited for it", async () => {
    const deadlines: unknown[] = []
    const sessions = appSessions({
      gateway: { issueCredential: async () => ({ credential: SECRET }) as never },
      connect: async () => ({
        live: noFeeds,
        appRelay: {
          onFollowTold: () => () => {},
          call: async (_method, _params, deadline) => {
            deadlines.push(deadline)
            return {}
          },
        },
        ...staysConnected,
        onClose: () => () => {},
        close: () => {},
      }),
      requestId: () => "r",
    })
    const { bridge } = frame(sessions, "a")
    bridge.heard({ id: 1, method: "sessions.create", params: {}, atLeastMs: 9_000 })
    await settle()
    bridge.heard({ id: 2, method: "sessions.create", params: {}, atLeastMs: 8_000 })
    bridge.heard({ id: 3, method: "issues.list", params: {} })
    await settle()
    expect(deadlines).toEqual([{ atLeastMs: 9_000 }, { atLeastMs: 8_000 }, undefined])
  })

  it("[PAGECLIENT-003|test|refusal-reaches-the-page] posts the gateway's message and details beside the code", async () => {
    const { bridge, posted } = answering(() =>
      Promise.reject(
        new NessaRpcError("revision_moved", "Changed", { revision: 7 }, "r", "no"),
      ),
    )
    bridge.heard({ id: 1, method: "records.set", params: {} })
    await settle()
    expect(posted).toEqual([
      {
        jsonrpc: "2.0",
        id: 1,
        error: {
          code: -32000,
          message: "revision_moved",
          data: {
            code: "revision_moved",
            message: "Changed",
            details: { revision: 7 },
            applied: "no",
          },
        },
      },
    ])
  })

  it("[PAGECLIENT-003|test|refusal-reaches-the-page] says a request was too large, so the page does not ask it again", async () => {
    const { bridge, posted } = answering(() =>
      Promise.reject(new NessaRequestTooLargeError("records.set", 70_000)),
    )
    bridge.heard({ id: 1, method: "records.set", params: {} })
    await settle()
    expect(posted).toMatchObject([
      { error: { data: { code: "request_too_large", applied: "no" } } },
    ])
  })

  it.each([
    [new NessaConnectionClosedError(1006, "lost"), "app_session_closed", "unknown"],
    [new AppSessionClosed(), "app_session_closed", "no"],
    [new NessaSessionUnavailableError(), "unavailable", "no"],
    [new NessaRpcError("busy", "Busy"), "busy", "unknown"],
    [new Error("timed out"), "unavailable", "unknown"],
  ] as const)(
    "[PAGECLIENT-008|test|refusal-says-applied] says of %s whether it may have happened",
    async (cause, code, applied) => {
      const { bridge, posted } = answering(() => Promise.reject(cause))
      bridge.heard({ id: 1, method: "records.set", params: {} })
      await settle()
      expect(posted).toMatchObject([{ error: { data: { code, applied } } }])
    },
  )
})

describe("a flood of calls while the app's session opens (PLUGIN-003)", () => {
  const tooMany = (id: number) => ({
    jsonrpc: "2.0",
    id,
    error: {
      code: -32000,
      message: "too_many_requests",
      data: { code: "too_many_requests", applied: "no" },
    },
  })

  it("holds at most pendingLimit calls, refuses the rest at once, and sends only those it held", async () => {
    let issue: (value: { credential: string }) => void = () => {}
    const { sessions, clients } = world(
      () =>
        new Promise((resolve) => {
          issue = resolve
        }),
    )
    const { bridge, posted } = frame(sessions, "a")
    for (let id = 0; id < 1_000; id++)
      bridge.heard({ id: id, method: "issues.list", params: { id } })
    expect(posted).toEqual(
      Array.from({ length: 1_000 - pendingLimit }, (_, at) => tooMany(pendingLimit + at)),
    )
    issue({ credential: SECRET })
    await settle()
    expect(clients[0]?.calls).toHaveLength(pendingLimit)
    expect(posted).toHaveLength(1_000)
    bridge.heard({ id: 1_000, method: "issues.list", params: {} })
    await settle()
    expect(posted.at(-1)).toEqual({
      jsonrpc: "2.0",
      id: 1_000,
      result: { method: "issues.list", credentialSeen: false },
    })
  })

  it("refuses a call whose payload would take the held bytes past their bound", async () => {
    const { sessions } = world(() => new Promise(() => {}))
    const { bridge, posted } = frame(sessions, "a")
    const half = "x".repeat(retainedBytesLimit / 2)
    bridge.heard({ id: 1, method: "issues.create", params: { body: half } })
    expect(posted).toEqual([])
    bridge.heard({ id: 2, method: "issues.create", params: { body: half } })
    expect(posted).toEqual([tooMany(2)])
  })
})

describe("a session that reconnects (PLUGIN-015)", () => {
  const lost = new NessaConnectionClosedError(1012, "restarting")
  const reconnecting = { status: "reconnecting", attempt: 1, error: lost } as const
  const closedWith = (id: number, applied: string) =>
    expect.objectContaining({
      id,
      error: expect.objectContaining({ data: { code: "app_session_closed", applied } }),
    })

  it("[PAGECLIENT-010|test|held-while-reconnecting] keeps a page's calls until it is back, and sends them on the same session", async () => {
    const { sessions, clients, issueCredential } = world()
    const { bridge, posted } = frame(sessions, "a")
    bridge.heard({ id: 1, method: "issues.list", params: {} })
    await settle()
    clients[0]?.turn(reconnecting)
    clients[0]?.turn({ ...reconnecting, attempt: 2 })
    bridge.heard({ id: 2, method: "issues.list", params: { again: true } })
    await settle()
    expect(posted).toHaveLength(1)
    expect(clients[0]?.calls).toHaveLength(1)
    clients[0]?.turn({ status: "connected" })
    await settle()
    expect(clients[0]?.calls[1]).toEqual(["issues.list", { again: true }])
    expect(posted).toHaveLength(2)
    expect(issueCredential).toHaveBeenCalledTimes(1)
  })

  it("[PAGECLIENT-010|test|held-while-reconnecting] answers at once for a call that was out, and once", async () => {
    let settleCall: (value: unknown) => void = () => {}
    let turn: (state: ConnectionState) => void = () => {}
    const sessions = appSessions({
      gateway: { issueCredential: async () => ({ credential: "x" }) as never },
      connect: async () => ({
        connectionState: { status: "connected" },
        onConnectionStateChange: (observer) => {
          turn = observer
          return () => {}
        },
        live: noFeeds,
        appRelay: {
          onFollowTold: () => () => {},
          call: () => new Promise((resolve) => (settleCall = resolve)),
        },
        onClose: () => () => {},
        close: () => {},
      }),
      requestId: () => "r",
    })
    const { bridge, posted } = frame(sessions, "a")
    bridge.heard({ id: 1, method: "issues.list", params: {} })
    await settle()
    turn(reconnecting)
    expect(posted).toEqual([closedWith(1, "unknown")])
    settleCall({})
    await settle()
    expect(posted).toHaveLength(1)
  })

  it("[PAGECLIENT-010|test|held-while-reconnecting] says a held call never left when the session does not come back", async () => {
    const { sessions, clients, issueCredential } = world()
    const { bridge, posted } = frame(sessions, "a")
    bridge.heard({ id: 1, method: "issues.list", params: {} })
    await settle()
    clients[0]?.turn(reconnecting)
    bridge.heard({ id: 2, method: "issues.create", params: {} })
    clients[0]?.close(lost)
    expect(posted.at(-1)).toEqual(closedWith(2, "no"))
    bridge.heard({ id: 3, method: "issues.list", params: {} })
    await settle()
    expect(issueCredential).toHaveBeenCalledTimes(2)
  })

  it("[PAGECLIENT-010|test|held-while-reconnecting] keeps the first call when the client dropped before it was handed over", async () => {
    const { sessions, connect, clients } = world()
    const made = connect.getMockImplementation()
    connect.mockImplementation(async (credential) => {
      const client = await (made as NonNullable<typeof made>)(credential)
      clients[0]?.turn(reconnecting)
      return client
    })
    const { bridge, posted } = frame(sessions, "a")
    bridge.heard({ id: 1, method: "issues.list", params: {} })
    await settle()
    expect(clients[0]?.calls).toEqual([])
    clients[0]?.turn({ status: "connected" })
    await settle()
    expect(clients[0]?.calls).toHaveLength(1)
    expect(posted).toHaveLength(1)
  })

  it("[PAGECLIENT-010|test|held-while-reconnecting] closes the client when the last page leaves while it reconnects", async () => {
    const { sessions, clients } = world()
    const { bridge } = frame(sessions, "a")
    bridge.heard({ id: 1, method: "issues.list", params: {} })
    await settle()
    clients[0]?.turn(reconnecting)
    bridge.end()
    expect(clients[0]?.closed).toBe(true)
  })
})

describe("a session that closes before it is heard (PLUGIN-015)", () => {
  it("refuses the frame's call when the client closed before its listener, and issues again on the next call", async () => {
    let issued = 0
    const connected: { closed: boolean; calls: number }[] = []
    const sessions = appSessions({
      gateway: {
        issueCredential: async () => {
          issued += 1
          return { credential: `x-${issued}` } as never
        },
      },
      connect: async () => {
        const record = { closed: connected.length === 0, calls: 0 }
        connected.push(record)
        return {
          live: noFeeds,
          appRelay: {
            onFollowTold: () => () => {},
            call: async (method) => {
              record.calls += 1
              return { method }
            },
          },
          ...staysConnected,
          onClose: (handler) => {
            if (record.closed) handler(new Error("closed"))
            return () => {}
          },
          close: () => {
            record.closed = true
          },
        }
      },
      requestId: () => "r",
    })
    const { bridge, posted } = frame(sessions, "a")
    bridge.heard({ id: 1, method: "issues.list", params: {} })
    await settle()
    expect(posted).toEqual([
      {
        jsonrpc: "2.0",
        id: 1,
        error: {
          code: -32000,
          message: "app_session_closed",
          data: { code: "app_session_closed", applied: "no" },
        },
      },
    ])
    bridge.heard({ id: 2, method: "issues.list", params: {} })
    await settle()
    expect(issued).toBe(2)
    expect(connected[1]?.calls).toBe(1)
    expect(posted[1]).toEqual({
      jsonrpc: "2.0",
      id: 2,
      result: { method: "issues.list" },
    })
  })
})

describe("a command the person picked", () => {
  const page = { appId: "student-workspace", view: "main" }
  const picked = (conversationId: string) => ({
    id: "side-chat",
    reference: { kind: "session" as const, sessionId: conversationId },
  })
  const told = (conversationId: string) => ({
    jsonrpc: "2.0",
    method: "nessa/command",
    params: picked(conversationId),
  })

  function listeningTo(commands = pickedCommands()) {
    const posted: { method: string }[] = []
    const { sessions } = world()
    const bridge = frameBridge(page.appId, shown, sessions, "a", noTabs, () =>
      commands.take(page),
    )
    commands.watch(page, () => bridge.commandWaiting())
    const poster = (message: unknown) => posted.push(message as { method: string })
    bridge.opened(poster)
    return { bridge, commands, posted, poster }
  }

  it("[PLUGCMD-003|unit|told-after-context] waits for the page to listen, and follows its view and place", () => {
    const { bridge, commands, posted } = listeningTo()
    commands.pick(page, picked("c1"))
    expect(posted).toEqual([])
    bridge.listening()
    expect(posted.map((each) => each.method)).toEqual([
      "nessa/app-context",
      "nessa/command",
    ])
    expect(posted[1]).toEqual(told("c1"))
  })

  it("[PLUGCMD-003|unit|told-once] tells a page once, also when it listens again or is loaded again", () => {
    const { bridge, commands, posted, poster } = listeningTo()
    commands.pick(page, picked("c1"))
    bridge.listening()
    bridge.listening()
    bridge.left()
    bridge.opened(poster)
    bridge.listening()
    expect(posted.filter((each) => each.method === "nessa/command")).toEqual([told("c1")])
  })

  it("[PLUGCMD-003|unit|open-view-is-told] tells a page that already listens, each time", () => {
    const { bridge, commands, posted } = listeningTo()
    bridge.listening()
    commands.pick(page, picked("c1"))
    commands.pick(page, picked("c2"))
    expect(posted.slice(1)).toEqual([told("c1"), told("c2")])
  })

  it("keeps a pick for the page that replaces one that left before it listened", () => {
    const { bridge, commands, posted, poster } = listeningTo()
    commands.pick(page, picked("c1"))
    bridge.left()
    bridge.opened(poster)
    bridge.listening()
    expect(posted.at(-1)).toEqual(told("c1"))
  })
})

describe("the app's own context", () => {
  const context = {
    jsonrpc: "2.0",
    method: "nessa/app-context",
    params: { ...shown, projectId: "ch_abcdefgh27" },
  }

  function pressedPage(call: (method: string) => Promise<unknown>, after?: After) {
    const { sessions } = world()
    const told: unknown[] = []
    const posted: unknown[] = []
    const bridge = frameBridge(
      "student-workspace",
      shown,
      { ...sessions, call: (_app, method) => call(method) },
      "a",
      {
        open: (tab, opens) => told.push({ tab, opens }),
        refused: (code) => told.push(code),
        ended: () => told.push("ended"),
        dropped: () => told.push("dropped"),
        inFront: () => true,
      },
      undefined,
      after,
    )
    bridge.opened((message) => posted.push(message))
    bridge.tabsDrawn(true)
    return { bridge, told, posted }
  }
  const askedPage = { kind: "page", url: "https://example.com/" }

  it("[APPTAB-002|unit|opens-only-on-yes] opens the tab the gateway allowed, once, and forgets it when the page goes", async () => {
    const { bridge, told } = pressedPage(async () => ({ opens: ["page", "session"] }))
    bridge.pressed()
    bridge.heard({ id: 1, method: "window.openTab", params: askedPage })
    expect(told).toEqual([])
    await settle()
    expect(told).toEqual([{ tab: askedPage, opens: ["page", "session"] }])
    bridge.end()
    expect(told.at(-1)).toBe("ended")
  })

  it("[APPTAB-002|unit|refusal-names-why] tells the page and the person the gateway's reason", async () => {
    const { bridge, told, posted } = pressedPage(async () => {
      throw new NessaRpcError("plugin_tab_not_its_own", "no")
    })
    bridge.pressed()
    bridge.heard({ id: 1, method: "window.openTab", params: askedPage })
    await settle()
    expect(told).toEqual(["plugin_tab_not_its_own"])
    expect(posted).toMatchObject([
      { id: 1, error: { data: { code: "plugin_tab_not_its_own" } } },
    ])
  })

  it("[APPTAB-003|unit|unasked-is-quiet] refuses a tab nobody pressed for without telling the person", async () => {
    const calls: string[] = []
    const { bridge, told, posted } = pressedPage(async (method) => calls.push(method))
    bridge.heard({ id: 1, method: "window.openTab", params: askedPage })
    await settle()
    expect(calls).toEqual([])
    expect(told).toEqual([])
    expect(posted).toMatchObject([
      { id: 1, error: { data: { code: "app_tab_needs_press" } } },
    ])
  })

  it("[APPTAB-003|unit|own-page-is-the-apps-to-show] leaves it to the app where to show its page in a window without tabs", async () => {
    const { bridge, told, posted } = pressedPage(async () => ({ opens: ["view"] }))
    bridge.tabsDrawn(false)
    const ask = (id: number, params: object) => {
      bridge.pressed()
      bridge.heard({ id, method: "window.openTab", params })
    }
    ask(1, { kind: "view", at: "run-1", title: "Run 1" })
    await settle()
    expect(told).toEqual([])
    ask(2, askedPage)
    await settle()
    expect(told).toEqual(["app_tabs_not_drawn"])
    expect(posted).toMatchObject(
      [1, 2].map((id) => ({ id, error: { data: { code: "app_tabs_not_drawn" } } })),
    )
  })

  it("[APPTAB-003|unit|press-lapses] keeps a press only for its time, counted from the last one", async () => {
    const timers: { ms: number; run: () => void; stopped: boolean }[] = []
    const after: After = (ms, run) => {
      const timer = { ms, run, stopped: false }
      timers.push(timer)
      return () => {
        timer.stopped = true
      }
    }
    const { bridge, posted } = pressedPage(async () => ({ opens: ["page"] }), after)
    bridge.pressed()
    bridge.pressed()
    expect(timers.map(({ ms, stopped }) => ({ ms, stopped }))).toEqual([
      { ms: pressLastsMs, stopped: true },
      { ms: pressLastsMs, stopped: false },
    ])
    timers[1]?.run()
    bridge.heard({ id: 1, method: "window.openTab", params: askedPage })
    await settle()
    expect(posted).toMatchObject([
      { id: 1, error: { data: { code: "app_tab_needs_press" } } },
    ])
    bridge.pressed()
    bridge.end()
    expect(timers.every(({ stopped }, index) => stopped || index === 1)).toBe(true)
  })

  it("[APPTAB-002|unit|replaced-page-opens-nothing] opens nothing for a page that was replaced", async () => {
    const { bridge, told } = pressedPage(async () => ({ opens: ["page"] }))
    bridge.pressed()
    bridge.heard({ id: 1, method: "window.openTab", params: askedPage })
    bridge.left()
    await settle()
    expect(told).toEqual(["dropped"])
  })

  function askingPage() {
    const { sessions } = world()
    const asks: unknown[] = []
    const posted: unknown[] = []
    let settle: ((answer: PickAnswer) => void) | undefined
    const bridge = frameBridge(
      "student-workspace",
      shown,
      sessions,
      "a",
      noTabs,
      undefined,
      () => () => {},
      undefined,
      {
        ask: (ask, answer) => {
          asks.push(ask)
          settle = answer
        },
        dropped: () => asks.push("dropped"),
      },
    )
    bridge.opened((message) => posted.push(message))
    return { bridge, asks, posted, settle: (answer: PickAnswer) => settle?.(answer) }
  }
  const forFolder = { kind: "folder", asks: "Where is the code?" }
  const folder = { machine: "local", machineName: "This Mac", path: "/code" }

  it("[APPPICK-001|unit|told-the-choice, closed-is-null] tells a pressed page what was chosen, or null", () => {
    const { bridge, asks, posted, settle } = askingPage()
    bridge.pressed()
    bridge.pick(1, forFolder)
    expect(asks).toEqual([forFolder])
    expect(posted).toEqual([])
    settle({ kind: "picked", picked: folder })
    bridge.pressed()
    bridge.pick(2, { kind: "model" })
    settle({ kind: "picked", picked: null })
    expect(posted).toEqual([
      { jsonrpc: "2.0", id: 1, result: { picked: folder } },
      { jsonrpc: "2.0", id: 2, result: { picked: null } },
    ])
  })

  it("[APPPICK-002|unit|needs-a-press, one-at-a-time, unknown-ask] opens nothing for an ask it refuses", () => {
    const { bridge, asks, posted } = askingPage()
    bridge.pick(1, forFolder)
    bridge.pressed()
    bridge.pick(2, { kind: "file" })
    bridge.pick(3, forFolder)
    bridge.pressed()
    bridge.pick(4, forFolder)
    expect(asks).toEqual([forFolder])
    expect(posted).toMatchObject([
      { id: 1, error: { data: { code: "app_pick_needs_press", applied: "no" } } },
      { id: 2, error: { data: { code: "invalid_request" } } },
      { id: 4, error: { data: { code: "app_pick_open" } } },
    ])
  })

  it("[APPPICK-003|unit|page-left] closes the picker with its page and tells the next page nothing", () => {
    const { bridge, asks, posted, settle } = askingPage()
    bridge.pressed()
    bridge.pick(1, forFolder)
    bridge.left()
    expect(asks).toEqual([forFolder, "dropped"])
    bridge.opened((message) => posted.push(message))
    settle({ kind: "picked", picked: folder })
    expect(posted).toEqual([])
    bridge.pressed()
    bridge.pick(1, forFolder)
    bridge.end()
    expect(asks).toEqual([forFolder, "dropped", forFolder, "dropped"])
  })

  it("tells each document the app's project once it listens, and nothing secret", () => {
    const { sessions } = world()
    const bridge = frameBridge("student-workspace", shown, sessions, "a", noTabs)
    const posted: unknown[] = []
    bridge.project("ch_abcdefgh27")
    bridge.opened((message) => posted.push(message))
    expect(posted).toEqual([])
    bridge.listening()
    bridge.left()
    bridge.opened((message) => posted.push(message))
    expect(posted).toEqual([context])
    bridge.listening()
    expect(posted).toEqual([context, context])
    expect(JSON.stringify(posted)).not.toContain(SECRET)
  })

  it("tells a listening document the project once it is known", () => {
    const { sessions } = world()
    const bridge = frameBridge("student-workspace", shown, sessions, "a", noTabs)
    const posted: unknown[] = []
    bridge.opened((message) => posted.push(message))
    bridge.listening()
    const before = { ...context, params: shown }
    expect(posted).toEqual([before])
    bridge.project("ch_abcdefgh27")
    bridge.project("ch_abcdefgh27")
    expect(posted).toEqual([before, context])
  })

  it("[COMPANION-007|unit|told-again-when-it-shows-another] tells a listening document what it shows now, once per change", () => {
    const { sessions } = world()
    const bridge = frameBridge(
      "phones",
      { view: "phone", place: "focus", sessionId: "chat-1" },
      sessions,
      "a",
      noTabs,
    )
    const posted: unknown[] = []
    bridge.at("udid-1")
    bridge.opened((message) => posted.push(message))
    bridge.listening()
    for (const at of ["udid-1", "udid-2", undefined]) bridge.at(at)
    const page = { view: "phone", place: "focus", sessionId: "chat-1" }
    expect(posted.map((message) => (message as { params: unknown }).params)).toEqual([
      { ...page, at: "udid-1" },
      { ...page, at: "udid-2" },
      page,
    ])
  })

  it("[APPPANE-005|unit|page-told-view-and-place] tells a page its view and place before it has a project", () => {
    const { sessions } = world()
    const bridge = frameBridge(
      "student-workspace",
      { view: "aside", place: "pane" },
      sessions,
      "a",
      noTabs,
    )
    const posted: unknown[] = []
    bridge.opened((message) => posted.push(message))
    bridge.listening()
    bridge.project("ch_abcdefgh27")
    const told = (params: unknown) => ({
      jsonrpc: "2.0",
      method: "nessa/app-context",
      params,
    })
    expect(posted).toEqual([
      told({ view: "aside", place: "pane" }),
      told({ view: "aside", place: "pane", projectId: "ch_abcdefgh27" }),
    ])
  })
})

describe("following through the frame bridge (PAGECLIENT-011)", () => {
  it("passes on as a follow only what a plugin may follow", () => {
    expect(isFollow("records.follow")).toBe(true)
    for (const method of ["records.list", "grants.follow", "sessions.answer", 7])
      expect(isFollow(method)).toBe(false)
  })

  const revoked = new NessaConnectionClosedError(4002, "")
  const lost = new NessaConnectionClosedError(1012, "restarting")
  const reconnecting = { status: "reconnecting", attempt: 1, error: lost } as const
  const follow = (id: string, followId: string) => ({
    id,
    method: "records.follow",
    params: { followId, prefix: "todo/" },
  })
  const ended = (followId: string) => ({
    jsonrpc: "2.0",
    method: "nessa/follow",
    params: { ended: true, payload: { followId, again: true } },
  })

  it("[PAGECLIENT-011|test|one-session-many-pages] gives each page its own changes under its own names", async () => {
    const { sessions, clients } = world()
    const one = frame(sessions, "one")
    const two = frame(sessions, "two")
    one.bridge.heard(follow("1", "f1"))
    two.bridge.heard(follow("1", "f1"))
    await settle()
    const ids = clients[0]?.calls.map(
      ([, params]) => (params as { followId: string }).followId,
    )
    expect(ids).toEqual(["one.0.f1", "two.0.f1"])
    expect(clients[0]?.calls[0]?.[1]).toMatchObject({ prefix: "todo/" })
    const payload = { followId: "two.0.f1", place: "7", change: { key: "todo/a" } }
    clients[0]?.tell({ ended: false, payload })
    clients[0]?.tell({ ended: false, payload: { followId: "gone.0.f1" } })
    clients[0]?.tell({ ended: false, payload: { followId: "f1" } })
    expect(one.posted).toHaveLength(1)
    expect(two.posted.slice(1)).toEqual([
      {
        jsonrpc: "2.0",
        method: "nessa/follow",
        params: { ended: false, payload: { ...payload, followId: "f1" } },
      },
    ])
  })

  it("[PAGECLIENT-011|test|stops-when-it-goes] stops what a page followed when it is replaced or closed", async () => {
    const { sessions, clients } = world()
    const kept = frame(sessions, "kept")
    const gone = frame(sessions, "gone")
    kept.bridge.heard(follow("1", "f1"))
    gone.bridge.heard(follow("1", "f1"))
    await settle()
    gone.bridge.left()
    expect(clients[0]?.calls.at(-1)).toEqual(["follows.stop", { followId: "gone.0.f1" }])
    gone.bridge.heard(follow("1", "f1"))
    gone.bridge.end()
    expect(clients[0]?.calls.slice(-2)).toEqual([
      ["records.follow", { followId: "gone.1.f1", prefix: "todo/" }],
      ["follows.stop", { followId: "gone.1.f1" }],
    ])
    expect(clients[0]?.closed).toBe(false)
  })

  it("[PAGECLIENT-011|test|ended-when-the-session-goes] tells a page its follow ended when the session drops", async () => {
    const { sessions, clients } = world()
    const { bridge, posted } = frame(sessions, "a")
    bridge.heard(follow("1", "f1"))
    await settle()
    clients[0]?.turn(reconnecting)
    clients[0]?.close(lost)
    expect(posted.slice(1)).toEqual([ended("f1")])
  })

  it("[PAGECLIENT-012|test|yields-while-it-reconnects] leaves the session to the window that took it while this one was away", async () => {
    const { sessions, clients, issueCredential } = world()
    const nobody = () => false
    const bridge = frameBridge(
      "notes",
      shown,
      sessions,
      "a",
      noTabs,
      undefined,
      undefined,
      nobody,
    )
    bridge.opened(() => {})
    bridge.heard(follow("1", "f1"))
    await settle()
    clients[0]?.turn(reconnecting)
    clients[0]?.close(new NessaRpcError("not_signed_in", "not_signed_in"))
    bridge.heard(follow("2", "f2"))
    await settle()
    expect(issueCredential).toHaveBeenCalledTimes(1)
    bridge.attended()
    await settle()
    expect(issueCredential).toHaveBeenCalledTimes(2)
  })

  it.each([true, false])(
    "[APPTAB-008|unit|page-behind-refused] takes a session back for a tab only when the page is in front (it is: %s)",
    async (inFront) => {
      const { sessions, clients, issueCredential } = world()
      const refused: string[] = []
      const bridge = frameBridge("notes", shown, sessions, "a", {
        ...noTabs,
        refused: (code) => refused.push(code),
        inFront: () => inFront,
      })
      bridge.opened(() => {})
      bridge.tabsDrawn(true)
      bridge.heard(follow("1", "f1"))
      await settle()
      bridge.pressed()
      bridge.heard({
        id: 2,
        method: "window.openTab",
        params: { kind: "page", url: "https://example.com/" },
      })
      clients[0]?.close(revoked)
      await settle()
      expect(issueCredential).toHaveBeenCalledTimes(inFront ? 2 : 1)
      expect(refused.includes("app_session_closed")).toBe(!inFront)
    },
  )

  it.each([true, false])(
    "[PAGECLIENT-012|test|yields-to-the-window-in-use] takes a revoked session back only where the person is (there: %s)",
    async (there) => {
      const { sessions, clients, issueCredential } = world()
      const bridge = frameBridge(
        "notes",
        shown,
        sessions,
        "a",
        noTabs,
        undefined,
        undefined,
        () => there,
      )
      bridge.opened(() => {})
      bridge.heard(follow("1", "f1"))
      await settle()
      clients[0]?.close(revoked)
      bridge.heard(follow("2", "f2"))
      await settle()
      expect(issueCredential).toHaveBeenCalledTimes(there ? 2 : 1)
      bridge.attended()
      await settle()
      expect(issueCredential).toHaveBeenCalledTimes(2)
      expect(clients[1]?.calls).toHaveLength(1)
    },
  )
})

describe("a live feed of a page (FEED-008)", () => {
  it.each([["left"], ["end"]] as const)(
    "[FEED-008|test|page-leaves] is carried by the app's own client and closed when the page has %s",
    async (goes) => {
      const readers: [string, string, LiveFeedReader][] = []
      let closed = 0
      const sessions: AppSessions = {
        want: () => {},
        release: () => false,
        call: () => Promise.resolve(),
        openFeed: (appId, ticket, reader) => {
          readers.push([appId, ticket, reader])
          return { close: () => void (closed += 1) }
        },
      }
      const { bridge, posted } = frame(sessions, "a")
      bridge.live({ type: "open", feed: "f1", ticket: "secret" })
      expect(readers[0]?.slice(0, 2)).toEqual(["student-workspace", "secret"])
      const packet = Uint8Array.of(1)
      void readers[0]?.[2].packet(packet)
      expect(posted).toEqual([
        {
          jsonrpc: "2.0",
          method: "nessa/live",
          params: { type: "packet", feed: "f1", packet },
        },
      ])
      bridge[goes]()
      expect(closed).toBe(1)
      if (goes === "end") bridge.live({ type: "open", feed: "f2", ticket: "late" })
      expect(readers).toHaveLength(1)
    },
  )

  it("[FEED-008|test|page-reads] opens on the client of the app's session, and is lost without one", async () => {
    const { sessions } = world()
    const ends: string[] = []
    sessions.openFeed("student-workspace", "secret", {
      packet: () => {},
      ended: (why) => void ends.push(why),
    })
    await settle()
    expect(ends).toEqual(["lost"])
    sessions.want("student-workspace", "a", () => {})
    await settle()
    expect(() =>
      sessions.openFeed("student-workspace", "secret", { packet: () => {} }),
    ).toThrow("no feed was expected")
  })
})
