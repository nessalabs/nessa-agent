// @vitest-environment jsdom
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest"
import { sandboxMethods } from "../model/sandbox-methods"
import {
  SandboxedDocumentFrame,
  pageCall,
  pageForget,
  pageOpen,
  pagePick,
  pageListening,
  pageActivated,
  pagePressed,
  pageTitlebar,
  titlebarTaken,
  pageFocused,
  pageKey,
  type FrameBridgeLink,
} from "./sandboxed-document-frame"

const sandbox = {
  url: "http://127.0.0.1:9999/proxy.html",
  origin: "http://127.0.0.1:9999",
}
let root: Root
let container: HTMLDivElement

beforeEach(() => {
  ;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true
  container = document.createElement("div")
  document.body.appendChild(container)
  root = createRoot(container)
})

afterEach(() => {
  act(() => root.unmount())
  container.remove()
})

function recorder() {
  const heard: unknown[] = []
  const said: string[] = []
  const link: FrameBridgeLink = {
    opened: () => said.push("opened"),
    listening: () => said.push("listening"),
    pressed: () => said.push("pressed"),
    heard: (call) => heard.push(call),
    forgotten: (id) => heard.push({ forgotten: id }),
    followHeard: () => heard.push({ followHeard: true }),
    live: (said) => heard.push({ live: said }),
    attended: () => {},
    open: () => said.push("open"),
    pick: (id, params) => said.push(`pick ${String(id)} ${JSON.stringify(params)}`),
    left: () => said.push("left"),
  }
  return { link, heard, said }
}

function say(data: unknown, source?: MessageEventSource | null) {
  const frame = container.querySelector("iframe")
  act(() => {
    window.dispatchEvent(
      new MessageEvent("message", {
        data,
        source: source === undefined ? frame?.contentWindow : source,
        origin: sandbox.origin,
      }),
    )
  })
}

function render(link: FrameBridgeLink, onCrashed?: () => void) {
  act(() =>
    root.render(
      <SandboxedDocumentFrame
        html="<p>app</p>"
        title="App"
        sandbox={sandbox}
        bridge={link}
        onCrashed={onCrashed}
      />,
    ),
  )
}

describe("a mounted frame's calls (PLUGIN-003)", () => {
  it("hears nessa/call only from its own frame, once a document is in it", () => {
    const { link, heard, said } = recorder()
    render(link, () => {})
    const call = {
      jsonrpc: "2.0",
      id: 1,
      method: pageCall,
      params: { method: "issues.create", params: { title: "Help" } },
    }
    say(call)
    expect(heard).toEqual([])
    say({ jsonrpc: "2.0", method: sandboxMethods.proxyReady, params: {} })
    expect(said).toEqual(["opened"])
    say(call, window)
    expect(heard).toEqual([])
    say(call)
    expect(heard).toEqual([{ id: 1, method: "issues.create", params: { title: "Help" } }])
  })

  it("says the document left when the proxy says so, and hears nothing after", () => {
    const { link, heard, said } = recorder()
    render(link, () => {})
    say({ jsonrpc: "2.0", method: sandboxMethods.proxyReady, params: {} })
    say({ jsonrpc: "2.0", method: sandboxMethods.appLeft, params: {} })
    expect(said).toEqual(["opened", "left"])
    say({
      jsonrpc: "2.0",
      id: 2,
      method: pageCall,
      params: { method: "issues.list", params: {} },
    })
    expect(heard).toEqual([])
  })

  it("passes no method for params that are not JSON", () => {
    const { link, heard } = recorder()
    render(link, () => {})
    say({ jsonrpc: "2.0", method: sandboxMethods.proxyReady, params: {} })
    say({
      jsonrpc: "2.0",
      id: 3,
      method: pageCall,
      params: { method: "issues.list", params: { at: Number.NaN } },
    })
    expect(heard).toEqual([{ id: 3, method: undefined, params: undefined }])
  })

  it.each([
    [240_000, { id: 4, method: "sessions.create", params: {}, atLeastMs: 240_000 }],
    [0, { id: 4 }],
    [1.5, { id: 4 }],
    [2 ** 31, { id: 4 }],
    ["240000", { id: 4 }],
  ])(
    "[PAGECLIENT-002|test|wait-reaches-the-session] passes a wait of %s only when a timer can hold it",
    (atLeastMs, expected) => {
      const { link, heard } = recorder()
      render(link, () => {})
      say({ jsonrpc: "2.0", method: sandboxMethods.proxyReady, params: {} })
      say({
        jsonrpc: "2.0",
        id: 4,
        method: pageCall,
        params: { method: "sessions.create", params: {}, atLeastMs },
      })
      expect(heard).toEqual([expected])
    },
  )

  it("[PAGECLIENT-009|test|given-up-is-not-sent] hears which call the page gave up", () => {
    const { link, heard } = recorder()
    render(link, () => {})
    const forget = (params?: unknown) =>
      say({ jsonrpc: "2.0", method: pageForget, params })
    forget({ id: "early" })
    say({ jsonrpc: "2.0", method: sandboxMethods.proxyReady, params: {} })
    forget({ id: "nessa-client-1" })
    forget()
    expect(heard).toEqual([{ forgotten: "nessa-client-1" }, { forgotten: undefined }])
  })

  it("[PAGECLIENT-001|test|there-before-the-page] writes the client before the page, and only where it is given", () => {
    const { link } = recorder()
    const posted: string[] = []
    const show = (client?: string) => {
      act(() =>
        root.render(
          <SandboxedDocumentFrame
            key={client}
            html="<p>app</p>"
            title="App"
            sandbox={sandbox}
            bridge={link}
            client={client}
          />,
        ),
      )
      const inside = container.querySelector("iframe")?.contentWindow as Window
      vi.spyOn(inside, "postMessage").mockImplementation((message: unknown) => {
        posted.push((message as { params: { html: string } }).params.html)
      })
      say({ jsonrpc: "2.0", method: sandboxMethods.proxyReady, params: {} })
    }
    show("theClient()")
    show()
    expect(posted[0]).toMatch(/theClient\(\)<\/script><p>app<\/p>$/)
    expect(posted[1]).not.toContain("theClient")
  })

  it("[PLUGIN-025|test|same-font, same-ground] hands the page Nessa's font and the color it stands on", () => {
    const { link } = recorder()
    const posted: string[] = []
    const show = (ground: string, fonts?: string) => {
      act(() =>
        root.render(
          <div style={{ background: "rgb(17, 17, 17)" }}>
            <div style={{ background: ground }}>
              <SandboxedDocumentFrame
                key={ground}
                html="<p>app</p>"
                title="App"
                sandbox={sandbox}
                bridge={link}
                injectHostTokens
                fonts={fonts}
              />
            </div>
          </div>,
        ),
      )
      const inside = container.querySelector("iframe")?.contentWindow as Window
      vi.spyOn(inside, "postMessage").mockImplementation((message: unknown) => {
        posted.push((message as { params: { html: string } }).params.html)
      })
      say({ jsonrpc: "2.0", method: sandboxMethods.proxyReady, params: {} })
    }
    show("rgb(250, 250, 250)", "@font-face{font-family:Nessa}")
    show("rgba(255, 255, 255, 0.04)")
    expect(posted[0]).toContain("--background:rgb(250, 250, 250);")
    expect(posted[0]).toContain("--nessa-page-ground:transparent;")
    expect(container.querySelector("iframe")?.style.colorScheme).toBe("light")
    expect(posted[0]).toContain("<style>@font-face{font-family:Nessa}</style>")
    expect(posted[1]).toContain("--background:rgb(17, 17, 17);")
    expect(posted[1]).not.toContain("@font-face")
  })

  it("says the document left when the frame goes", () => {
    const { link, said } = recorder()
    render(link, () => {})
    say({ jsonrpc: "2.0", method: sandboxMethods.proxyReady, params: {} })
    act(() => root.render(<div />))
    expect(said).toEqual(["opened", "left"])
  })

  it("says the document listens only once one is in it, and again to a new bridge", () => {
    const first = recorder()
    render(first.link, () => {})
    say({ jsonrpc: "2.0", method: pageListening })
    expect(first.said).toEqual([])
    say({ jsonrpc: "2.0", method: sandboxMethods.proxyReady, params: {} })
    say({ jsonrpc: "2.0", method: pageListening }, window)
    say({ jsonrpc: "2.0", method: pageListening })
    expect(first.said).toEqual(["opened", "listening"])
    const second = recorder()
    render(second.link, () => {})
    expect(second.said).toEqual(["opened", "listening"])
  })

  it("forgets that a document listened once it leaves", () => {
    const first = recorder()
    render(first.link, () => {})
    say({ jsonrpc: "2.0", method: sandboxMethods.proxyReady, params: {} })
    say({ jsonrpc: "2.0", method: pageListening })
    say({ jsonrpc: "2.0", method: sandboxMethods.appLeft, params: {} })
    say({ jsonrpc: "2.0", method: sandboxMethods.proxyReady, params: {} })
    const second = recorder()
    render(second.link, () => {})
    expect(second.said).toEqual(["opened"])
  })
})

describe("a press in the page (APPPANE-003)", () => {
  function proofGiven(): string {
    const view = container.querySelector("iframe")?.contentWindow
    if (!view) throw new Error("no frame")
    const post = vi.spyOn(view, "postMessage").mockImplementation(() => {})
    say({ jsonrpc: "2.0", method: sandboxMethods.proxyReady, params: {} })
    const sent = JSON.stringify(post.mock.calls)
    const proof = /proof=\\+"([0-9a-f-]{36})/.exec(sent)?.[1]
    if (!proof) throw new Error("the page was given no proof")
    return proof
  }

  it("[APPPANE-003|unit|press-focuses-pane] is heard only from Nessa's own script in this page", () => {
    let presses = 0
    act(() =>
      root.render(
        <SandboxedDocumentFrame
          html="<p>app</p>"
          title="App"
          sandbox={sandbox}
          onPressed={() => (presses += 1)}
        />,
      ),
    )
    const proof = proofGiven()
    const pressed = { jsonrpc: "2.0", method: pagePressed, params: { proof } }
    say({ jsonrpc: "2.0", method: pagePressed })
    say({ ...pressed, params: { proof: "guessed" } })
    expect(presses).toBe(0)
    say(pressed, window)
    expect(presses).toBe(0)
    say(pressed)
    expect(presses).toBe(1)
  })

  it("[TITLEBAR-003|unit|plugin-page-moves-and-zooms] hands on a titlebar press only on Nessa's own proof, and says it was taken", () => {
    render(recorder().link)
    const press = {
      type: "press",
      at: { x: 1, y: 4 },
      clicks: 2,
      control: false,
      scrollEnds: [],
    }
    const params = { proof: proofGiven(), said: press }
    const heard: unknown[] = []
    const take = (event: Event) => {
      heard.push((event as CustomEvent).detail)
      event.preventDefault()
    }
    window.addEventListener("nessa:frame-titlebar", take)
    const view = container.querySelector("iframe")?.contentWindow as Window
    const post = vi.spyOn(view, "postMessage").mockImplementation(() => {})
    post.mockClear()
    say({ jsonrpc: "2.0", method: pageTitlebar, params: { ...params, proof: "guessed" } })
    say({ jsonrpc: "2.0", method: pageTitlebar, params }, window)
    say({
      jsonrpc: "2.0",
      method: pageTitlebar,
      params: { ...params, said: { ...press, type: "close" } },
    })
    say({
      jsonrpc: "2.0",
      method: pageTitlebar,
      params: { ...params, said: { ...press, at: { x: 1, y: -4 } } },
    })
    expect(heard).toEqual([])
    expect(post).not.toHaveBeenCalled()
    container.setAttribute("data-under-cover", "")
    say({ jsonrpc: "2.0", method: pageTitlebar, params })
    container.removeAttribute("data-under-cover")
    expect(heard).toEqual([])
    say({ jsonrpc: "2.0", method: pageTitlebar, params })
    const up = { type: "move", at: { x: 1, y: -4 }, held: true }
    say({ jsonrpc: "2.0", method: pageTitlebar, params: { ...params, said: up } })
    window.removeEventListener("nessa:frame-titlebar", take)
    expect(heard).toEqual([press, up])
    expect(JSON.stringify(post.mock.calls)).toContain(titlebarTaken)
  })

  it("[APPTAB-002|unit|one-ask-per-press] tells the bridge of a press or a key only on Nessa's own proof", () => {
    const { link, said } = recorder()
    render(link)
    const params = { proof: proofGiven() }
    said.length = 0
    for (const method of [pagePressed, pageActivated]) {
      say({ jsonrpc: "2.0", method })
      say({ jsonrpc: "2.0", method, params: { proof: "guessed" } })
      say({ jsonrpc: "2.0", method, params }, window)
    }
    expect(said).toEqual([])
    say({ jsonrpc: "2.0", method: pagePressed, params })
    say({ jsonrpc: "2.0", method: pageActivated, params })
    expect(said).toEqual(["pressed", "pressed"])
  })

  it("[APPPANE-003|test|the-windows-key-leaves-the-page] hands the window its one key only while its own frame has the keyboard", () => {
    let keys = 0
    act(() =>
      root.render(
        <SandboxedDocumentFrame
          html="<p>app</p>"
          title="App"
          sandbox={sandbox}
          onHostKey={() => (keys += 1)}
        />,
      ),
    )
    const key = { jsonrpc: "2.0", method: pageKey, params: { proof: proofGiven() } }
    say(key)
    expect(keys).toBe(0)
    container.querySelector("iframe")?.focus()
    say({ jsonrpc: "2.0", method: pageKey })
    say(key, window)
    expect(keys).toBe(0)
    say(key)
    expect(keys).toBe(1)
  })

  it("[APPPANE-003|test|the-windows-key-leaves-the-page] ignores the key of a page that has just taken the keyboard", () => {
    let keys = 0
    act(() =>
      root.render(
        <SandboxedDocumentFrame
          html="<p>app</p>"
          title="App"
          sandbox={sandbox}
          onPressed={() => {}}
          onHostKey={() => (keys += 1)}
        />,
      ),
    )
    const params = { proof: proofGiven() }
    container.querySelector("iframe")?.focus()
    say({ jsonrpc: "2.0", method: pageFocused })
    say({ jsonrpc: "2.0", method: pageKey, params })
    expect(keys).toBe(0)
    say({ jsonrpc: "2.0", method: pagePressed, params })
    say({ jsonrpc: "2.0", method: pageKey, params })
    expect(keys).toBe(1)
  })

  it("[APPREF-001|test|only-the-page-in-use] [APPREF-002|test|hidden-page-may-not-ask] opens a reference only for a page that is shown and has the keyboard", () => {
    const opened: unknown[] = []
    const asked: { id: unknown; show: () => string | undefined }[] = []
    act(() =>
      root.render(
        <SandboxedDocumentFrame
          html="<p>app</p>"
          title="App"
          sandbox={sandbox}
          onPressed={() => {}}
          onOpen={(reference) => {
            opened.push(reference)
            return opened.length === 1 ? undefined : "not_found"
          }}
          bridge={{
            ...recorder().link,
            open: (id, _reference, show) => asked.push({ id, show }),
          }}
        />,
      ),
    )
    const params = { proof: proofGiven() }
    const frame = container.querySelector("iframe")
    const post = vi.mocked((frame?.contentWindow as Window).postMessage)
    const reference = { kind: "chat", conversationId: "c1" }
    const ask = (id: unknown) => {
      post.mockClear()
      say({ jsonrpc: "2.0", id, method: pageOpen, params: reference })
      return post.mock.calls.map(([message]) => message)
    }
    const refused = (id: number, code: string) => [
      {
        jsonrpc: "2.0",
        id,
        error: { code: -32000, message: code, data: { code, applied: "no" } },
      },
    ]
    expect(ask(1)).toEqual(refused(1, "not_focused"))
    frame?.focus()
    say({ jsonrpc: "2.0", method: pageFocused })
    expect(ask(2)).toEqual(refused(2, "not_focused"))
    expect(opened).toEqual([])
    say({ jsonrpc: "2.0", method: pagePressed, params })
    expect(ask(3)).toEqual([])
    expect(asked.map(({ id }) => id)).toEqual([3])
    expect(opened).toEqual([])
    const show = asked[0]?.show
    expect(show?.()).toBeUndefined()
    expect(show?.()).toBe("not_found")
    expect(opened).toEqual([reference, reference])
    container.setAttribute("inert", "")
    expect(show?.()).toBe("not_focused")
    expect(ask(5)).toEqual(refused(5, "not_focused"))
    container.removeAttribute("inert")
    expect(opened).toHaveLength(2)
    const endless: Record<string, unknown> = { kind: "chat", conversationId: "c1" }
    endless.self = endless
    post.mockClear()
    say({ jsonrpc: "2.0", id: 6, method: pageOpen, params: endless })
    expect(post.mock.calls.map(([message]) => message)).toEqual(
      refused(6, "invalid_request"),
    )
    expect(asked).toHaveLength(1)
  })

  it("passes on what a page asks the person for only while it has the keyboard", () => {
    const { link, said } = recorder()
    act(() =>
      root.render(
        <SandboxedDocumentFrame
          html="<p>hi</p>"
          title="Page"
          sandbox={sandbox}
          bridge={link}
        />,
      ),
    )
    proofGiven()
    const frame = container.querySelector("iframe")
    const post = vi.mocked((frame?.contentWindow as Window).postMessage)
    post.mockClear()
    said.length = 0
    say({ jsonrpc: "2.0", id: 1, method: pagePick, params: { kind: "model" } })
    expect(said).toEqual([])
    expect(post.mock.calls.map(([message]) => message)).toMatchObject([
      { id: 1, error: { data: { code: "not_focused" } } },
    ])
    frame?.focus()
    say({ jsonrpc: "2.0", id: 2, method: pagePick, params: { kind: "model" } })
    expect(said).toEqual(['pick 2 {"kind":"model"}'])
  })

  it("[APPREF-004|test|pick-lets-its-page-open, newer-pick-stops-an-older-ask] lets a page without the keyboard ask while a pick allows it, before and after the gateway answers", () => {
    const asked: (() => string | undefined)[] = []
    const opened: unknown[][] = []
    const first = {}
    let pass: object | undefined = first
    act(() =>
      root.render(
        <SandboxedDocumentFrame
          html="<p>hi</p>"
          title="Page"
          sandbox={sandbox}
          onOpen={(...asks) => {
            opened.push(asks)
            return undefined
          }}
          openPass={() => pass}
          bridge={{
            ...recorder().link,
            open: (_id, _reference, show) => asked.push(show),
          }}
        />,
      ),
    )
    proofGiven()
    const reference = { kind: "chat", conversationId: "c1" }
    const ask = (id: number) =>
      say({
        jsonrpc: "2.0",
        id,
        method: pageOpen,
        params: { ...reference, opens: "here" },
      })
    ask(1)
    expect(asked).toHaveLength(1)
    pass = undefined
    expect(asked[0]?.()).toBe("not_focused")
    ask(2)
    expect(asked).toHaveLength(1)
    pass = first
    container.setAttribute("inert", "")
    expect(asked[0]?.()).toBe("not_focused")
    container.removeAttribute("inert")
    const elsewhere = document.createElement("iframe")
    container.append(elsewhere)
    elsewhere.focus()
    expect(asked[0]?.()).toBe("not_focused")
    elsewhere.remove()
    pass = {}
    expect(asked[0]?.()).toBe("not_focused")
    pass = first
    expect(asked[0]?.()).toBeUndefined()
    expect(opened).toEqual([[reference, "here"]])
  })
})
