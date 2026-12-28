import { describe, expect, it, vi } from "vitest"
import type { GatewaySnapshot } from "../model/gateway-id"
import type { SshForwardView, SshRegistration } from "../model/ssh-hosts"
import type { SshGatewayInput } from "./gateway-registry"
import { createSshHosts, type SshHostsPorts } from "./ssh-hosts"

const lab: SshRegistration = {
  remoteGatewayId: "reg-1",
  sshAlias: "lab",
  gatewayId: "gw-lab",
  buildVersion: "0.2.1",
  localPort: 51234,
}

const view = (over: Partial<SshForwardView> = {}): SshForwardView => ({
  forward: 1,
  seq: 1,
  gatewayId: "gw-lab",
  sshAlias: "lab",
  port: 51234,
  phase: "starting",
  generation: 1,
  fails: 0,
  detail: null,
  ...over,
})

function deferred<T>() {
  let resolve!: (value: T) => void
  const promise = new Promise<T>((done) => (resolve = done))
  return { promise, resolve }
}

function setup(over: Partial<SshHostsPorts> = {}) {
  let registered: readonly SshRegistration[] = [lab]
  let report: ((view: SshForwardView) => void) | undefined
  let snapshots: ((gateways: readonly GatewaySnapshot[]) => void) | undefined
  let onChanged: (() => void) | undefined
  const unsubscribeRegistrations = vi.fn(() => {
    onChanged = undefined
  })
  const synced: (readonly SshGatewayInput[])[] = []
  const ports: SshHostsPorts = {
    registrations: vi.fn(async () => registered),
    onRegistrationsChanged: (changed) => {
      onChanged = changed
      return unsubscribeRegistrations
    },
    credential: vi.fn(async (id: string) => `tok-${id}`),
    appVersion: async () => "0.2.2",
    forwards: {
      hold: vi.fn(async (hosts: readonly { gatewayId: string; localPort: number }[]) =>
        hosts.map((host) => view({ port: host.localPort + 1 })),
      ),
      retry: vi.fn(async () => {}),
      onChanged: async (changed) => {
        report = changed
        return () => {
          report = undefined
        }
      },
    },
    run: vi.fn(async (action: string) =>
      action === "list"
        ? { ok: true, hosts: [{ name: "lab" }, { name: "pi" }] }
        : { ok: true },
    ),
    open: vi.fn(async () => {}),
    registry: {
      syncSshHosts: (hosts) => synced.push(hosts),
      subscribe: (listener) => {
        snapshots = listener
        return () => {}
      },
    },
    ...over,
  }
  const hosts = createSshHosts(ports)
  return {
    hosts,
    ports,
    synced,
    unsubscribeRegistrations,
    setRegistered: (next: readonly SshRegistration[]) => (registered = next),
    registrationsChanged: () => onChanged?.(),
    report: (next: SshForwardView) => report?.(next),
    snapshot: (status: GatewaySnapshot["status"]) =>
      snapshots?.([
        {
          gatewayId: "gw-lab",
          label: "lab",
          url: "ws://127.0.0.1:51235/",
          isLocal: false,
          status,
          sshHost: { alias: "lab", registrationId: "reg-1" },
          updatedAtMs: 0,
        },
      ]),
  }
}

describe("SSH hosts controller", () => {
  it("holds a forward per added host and an entry at the port the app bound", async () => {
    const { hosts, ports, synced } = setup()
    await hosts.sync()
    expect(ports.forwards.hold).toHaveBeenCalledWith([
      { gatewayId: "gw-lab", sshAlias: "lab", localPort: 51234 },
    ])
    expect(synced.at(-1)).toEqual([
      {
        gatewayId: "gw-lab",
        alias: "lab",
        registrationId: "reg-1",
        url: "ws://127.0.0.1:51235",
        credential: "tok-reg-1",
      },
    ])
  })

  it("[DOCAWAY-004|test|briefly-missing] says which hosts are registered once it read them, also one without a forward", async () => {
    const { hosts, ports, synced, setRegistered } = setup()
    expect(hosts.registered()).toBeUndefined()
    vi.mocked(ports.forwards.hold).mockResolvedValue([])
    await hosts.sync()
    expect(synced.at(-1)).toEqual([])
    expect(hosts.registered()).toEqual(["gw-lab"])
    setRegistered([])
    await hosts.sync()
    expect(hosts.registered()).toEqual([])
  })

  it("forgets a removed host's entry before its forward is let go", async () => {
    const order: string[] = []
    const { hosts, ports, synced, setRegistered } = setup()
    await hosts.sync()
    vi.mocked(ports.forwards.hold).mockImplementation(async (wanted) => {
      order.push(`hold ${wanted.length} after ${synced.at(-1)?.length}`)
      return []
    })
    setRegistered([])
    await hosts.sync()
    expect(order).toEqual(["hold 0 after 0"])
    expect(synced.at(-1)).toEqual([])
  })

  it("runs one sync at a time, and once more for any asked meanwhile", async () => {
    const gate = deferred<readonly SshRegistration[]>()
    const registrations = vi
      .fn<SshHostsPorts["registrations"]>()
      .mockReturnValueOnce(gate.promise)
      .mockResolvedValue([])
    const { hosts, synced } = setup({ registrations })
    const first = hosts.sync()
    void hosts.sync()
    void hosts.sync()
    gate.resolve([lab])
    await first
    expect(registrations).toHaveBeenCalledTimes(2)
    expect(synced.at(-1)).toEqual([])
  })

  it("keeps the newest report over an older answer, and drops reports for hosts not held", async () => {
    const { hosts, report, snapshot } = setup()
    await hosts.sync()
    await hosts.list()
    snapshot("connected")
    report(view({ phase: "up", port: 51235, seq: 2 }))
    expect(hosts.view().rows[0]).toMatchObject({
      alias: "lab",
      buttons: ["update", "open", "remove"],
    })
    report(view({ phase: "starting", seq: 1 }))
    expect(hosts.view().rows[0].buttons).toContain("open")
    report(view({ gatewayId: "gw-gone", phase: "needsAuth", seq: 9 }))
    expect(hosts.view().rows.map((row) => row.alias)).toEqual(["lab", "pi"])
  })

  it("keeps a report that arrives while the first sync still reads credentials", async () => {
    const gate = deferred<string>()
    const { hosts, ports, report, snapshot } = setup({ credential: () => gate.promise })
    const syncing = hosts.sync()
    await vi.waitFor(() => expect(ports.forwards.hold).toHaveBeenCalled())
    report(view({ phase: "up", port: 51235, seq: 2 }))
    gate.resolve("tok")
    await syncing
    await hosts.list()
    snapshot("connected")
    expect(hosts.view().rows[0].buttons).toContain("open")
  })

  it("syncs again when a held host's old forward reports removed, and not for one let go", async () => {
    const { hosts, ports, report, setRegistered } = setup()
    await hosts.sync()
    expect(ports.registrations).toHaveBeenCalledTimes(1)
    report(view({ forward: 1, seq: 9, phase: "removed" }))
    await vi.waitFor(() => expect(ports.registrations).toHaveBeenCalledTimes(2))
    setRegistered([])
    await hosts.sync()
    report(view({ forward: 2, seq: 9, phase: "removed" }))
    await Promise.resolve()
    expect(ports.registrations).toHaveBeenCalledTimes(3)
  })

  it("[TOAST-003|test|ssh-action-refused] shows a press while it runs, ignores another, and hands a refusal to the failure port", async () => {
    const gate = deferred<unknown>()
    const run = vi.fn(async (action: string) =>
      action === "list" ? { hosts: [{ name: "lab" }, { name: "pi" }] } : gate.promise,
    )
    const failed = vi.fn()
    const { hosts, ports } = setup({ run, failed })
    await hosts.list()
    const pressed = hosts.press("add", "pi")
    expect(hosts.view().rows[1]).toMatchObject({ busy: "add", buttons: [] })
    void hosts.press("add", "pi")
    gate.resolve({ ok: false, refusal: "unsupported_libc", detail: "musl" })
    await pressed
    expect(run.mock.calls.filter(([action]) => action === "add")).toHaveLength(1)
    expect(hosts.view().rows[1]).toMatchObject({ buttons: ["add"] })
    expect(failed.mock.calls).toEqual([
      [{ alias: "pi", action: "add", code: "unsupported_libc", detail: "musl" }],
    ])
    expect(ports.registrations).toHaveBeenCalled()
  })

  it("[TOAST-003|test|ssh-retry-succeeds] tells the success port when a press that failed before goes through", async () => {
    const failed = vi.fn()
    const succeeded = vi.fn()
    let refuse = true
    const run = vi.fn(async (action: string) =>
      action === "list"
        ? { hosts: [{ name: "pi" }] }
        : refuse
          ? { ok: false, refusal: "ssh_failed", detail: "timeout" }
          : { ok: true },
    )
    const { hosts } = setup({ run, failed, succeeded })
    await hosts.list()
    await hosts.press("add", "pi")
    expect(succeeded).not.toHaveBeenCalled()
    refuse = false
    await hosts.press("add", "pi")
    expect(failed).toHaveBeenCalledTimes(1)
    expect(succeeded.mock.calls).toEqual([["pi", "add"]])
  })

  it("adds again by forgetting the refused registration first, so add mints a new one", async () => {
    const { hosts, ports } = setup()
    await hosts.list()
    await hosts.press("addAgain", "lab")
    expect(
      vi.mocked(ports.run).mock.calls.filter(([action]) => action !== "list"),
    ).toEqual([
      ["remove", "lab"],
      ["add", "lab"],
    ])
  })

  it("asks the app's forward to retry by the host's gateway", async () => {
    const { hosts, ports } = setup()
    await hosts.sync()
    await hosts.press("retry", "lab")
    expect(ports.forwards.retry).toHaveBeenCalledWith("gw-lab")
  })

  it("lets a removed host go: its entry and its forward", async () => {
    const { hosts, ports, synced, setRegistered } = setup()
    await hosts.sync()
    setRegistered([])
    await hosts.press("remove", "lab")
    expect(ports.run).toHaveBeenCalledWith("remove", "lab")
    expect(ports.forwards.hold).toHaveBeenLastCalledWith([])
    expect(synced.at(-1)).toEqual([])
  })

  it("drops a removed host at once when the gateway reports the list changed", async () => {
    const order: string[] = []
    const { hosts, ports, synced, setRegistered, registrationsChanged } = setup()
    await hosts.sync()
    expect(hosts.registered()).toEqual(["gw-lab"])
    vi.mocked(ports.forwards.hold).mockImplementation(async (wanted) => {
      order.push(`hold ${wanted.length} after ${synced.at(-1)?.length}`)
      return []
    })
    setRegistered([])
    registrationsChanged()
    await vi.waitFor(() => {
      expect(hosts.registered()).toEqual([])
    })
    expect(order).toEqual(["hold 0 after 0"])
    expect(synced.at(-1)).toEqual([])
  })

  it("stops watching registration changes when disposed", async () => {
    const { hosts, ports, unsubscribeRegistrations, registrationsChanged } = setup()
    await hosts.sync()
    hosts.dispose()
    expect(unsubscribeRegistrations).toHaveBeenCalledTimes(1)
    registrationsChanged()
    expect(ports.registrations).toHaveBeenCalledTimes(1)
  })
})
