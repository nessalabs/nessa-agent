import { describe, expect, it } from "vitest"
import { askForHelp, hostBridge, HostRefusal } from "./host"

function harness() {
  const posted: unknown[] = []
  let deliver: (data: unknown) => void = () => {}
  const host = hostBridge({
    post: (message) => posted.push(message),
    listen: (handler) => {
      deliver = handler
    },
  })
  return { host, posted, deliver: (data: unknown) => deliver(data) }
}

describe("the student workspace asks Nessa through its host (PLUGIN-003)", () => {
  it("says it listens once its listener is in place, before anything else", () => {
    const posted: unknown[] = []
    let listening = false
    hostBridge({
      post: (message) => posted.push({ listening, message }),
      listen: () => {
        listening = true
      },
    })
    expect(posted).toEqual([
      { listening: true, message: { jsonrpc: "2.0", method: "nessa/ready" } },
    ])
  })

  it("asks for help in its own project with an agent lead, and reads the answer", async () => {
    const { host, posted, deliver } = harness()
    deliver({
      jsonrpc: "2.0",
      method: "nessa/app-context",
      params: { projectId: "ch_abcdefgh27" },
    })
    const asked = askForHelp(host, "Help with Systems & Algorithms")
    expect(posted).toEqual([
      { jsonrpc: "2.0", method: "nessa/ready" },
      {
        jsonrpc: "2.0",
        id: 1,
        method: "nessa/call",
        params: {
          method: "issue.create",
          params: {
            projectId: "ch_abcdefgh27",
            title: "Help with Systems & Algorithms",
            startLead: {},
          },
        },
      },
    ])
    deliver({ jsonrpc: "2.0", id: 1, result: { number: 4 } })
    await expect(asked).resolves.toEqual({ number: 4 })
  })

  it("says the host's refusal and asks nothing before it knows its project", async () => {
    const { host, posted, deliver } = harness()
    await expect(askForHelp(host, "Help")).rejects.toEqual(
      new HostRefusal("app_unavailable"),
    )
    expect(posted).toEqual([{ jsonrpc: "2.0", method: "nessa/ready" }])
    deliver({
      jsonrpc: "2.0",
      method: "nessa/app-context",
      params: { projectId: "nope" },
    })
    expect(host.project()).toBeUndefined()
    deliver({
      jsonrpc: "2.0",
      method: "nessa/app-context",
      params: { projectId: "default" },
    })
    const asked = askForHelp(host, "Help")
    deliver({ jsonrpc: "2.0", id: 1, error: { code: -32000, message: "forbidden" } })
    await expect(asked).rejects.toEqual(new HostRefusal("forbidden"))
  })
})
