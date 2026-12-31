import { shellWord } from "../../model/shell-word"
import { readFileSync } from "node:fs"
import { describe, expect, it } from "vitest"
import {
  heldForwards,
  newerForward,
  olderVersion,
  readHostListing,
  failureNote,
  refusalOf,
  refusalWords,
  sshHostRows,
  type SshForwardView,
  type SshHostRowsInput,
} from "./ssh-hosts"

const forward = (over: Partial<SshForwardView> = {}): SshForwardView => ({
  forward: 1,
  seq: 1,
  gatewayId: "gw-lab",
  sshAlias: "lab",
  port: 51234,
  phase: "up",
  generation: 1,
  fails: 0,
  detail: null,
  ...over,
})

const registration = {
  remoteGatewayId: "reg-1",
  sshAlias: "lab",
  gatewayId: "gw-lab",
  buildVersion: "0.2.1",
  localPort: 51234,
}

function input(over: Partial<SshHostRowsInput> = {}): SshHostRowsInput {
  return {
    listing: [{ name: "lab", resolves: "lab.example.com" }, { name: "pi" }],
    registrations: [registration],
    forwards: new Map([["gw-lab", forward()]]),
    statuses: new Map([["gw-lab", "connected"]]),
    runs: new Map(),
    appVersion: "0.2.2",
    ...over,
  }
}

describe("SSH host rows", () => {
  it("names one state per row, with the address, version and last failure it knows", () => {
    const lab = (over: Partial<SshHostRowsInput>) =>
      sshHostRows(input(over)).find((row) => row.alias === "lab")
    expect(lab({})).toMatchObject({
      state: "connected",
      resolves: "lab.example.com",
      version: "0.2.1",
    })
    expect(lab({ forwards: new Map() })?.state).toBe("connecting")
    expect(
      lab({ forwards: new Map([["gw-lab", forward({ phase: "needsAuth" })]]) })?.state,
    ).toBe("needsAuth")
    expect(
      lab({
        forwards: new Map([["gw-lab", forward({ phase: "unreachable", fails: 3 })]]),
      })?.state,
    ).toBe("unreachable")
    expect(lab({ statuses: new Map([["gw-lab", "auth-refused"]]) })?.state).toBe(
      "refused",
    )
    expect(
      lab({ runs: new Map([["lab", { kind: "running", action: "update" }]]) }),
    ).toMatchObject({ state: "busy", busy: "update", version: "0.2.1" })
    expect(
      lab({
        runs: new Map([
          ["lab", { kind: "failed", action: "update", code: "busy", detail: "busy" }],
        ]),
      }),
    ).toMatchObject({
      state: "connected",
      said: "Connected",
    })
    const pi = sshHostRows(input()).find((row) => row.alias === "pi")
    expect(pi).toMatchObject({ state: "notAdded" })
    expect(pi?.version).toBeUndefined()
    expect(pi?.resolves).toBeUndefined()
  })

  it("offers Update only when the host runs an older release than the app", () => {
    const [lab, pi] = sshHostRows(input())
    expect(lab).toMatchObject({
      alias: "lab",
      added: true,
      resolves: "lab.example.com",
      version: "0.2.1",
      buttons: ["update", "open", "remove"],
      updateTo: "0.2.2",
    })
    expect(pi).toMatchObject({ alias: "pi", added: false, buttons: ["add"] })
    const [current] = sshHostRows(input({ appVersion: "0.2.1" }))
    expect(current.buttons).toEqual(["open", "remove"])
    expect(current.updateTo).toBeUndefined()
  })

  it("says what the forward needs: sign in, or retry after it gave up", () => {
    const [needs] = sshHostRows(
      input({ forwards: new Map([["gw-lab", forward({ phase: "needsAuth" })]]) }),
    )
    expect(needs).toMatchObject({
      command: "ssh lab",
      afterSignIn: "retry",
      buttons: ["retry", "remove"],
    })
    const [gaveUp] = sshHostRows(
      input({
        forwards: new Map([["gw-lab", forward({ phase: "unreachable", fails: 5 })]]),
      }),
    )
    expect(gaveUp.why).toBe("Not reachable after 5 tries")
    expect(gaveUp.buttons).toEqual(["retry", "remove"])
  })

  it("offers Add again for a refused credential or another gateway at the host", () => {
    for (const [status, why] of [
      ["auth-refused", "reinstalled"],
      ["refused", "Another Nessa"],
    ] as const) {
      const [row] = sshHostRows(input({ statuses: new Map([["gw-lab", status]]) }))
      expect(row.buttons).toEqual(["addAgain", "remove"])
      expect(row.why).toContain(why)
    }
  })

  it("is connecting until both the forward is up and the entry connected", () => {
    const [starting] = sshHostRows(
      input({ forwards: new Map([["gw-lab", forward({ phase: "backoff" })]]) }),
    )
    expect(starting).toMatchObject({
      said: "Connecting…",
      buttons: ["remove"],
    })
    const [entry] = sshHostRows(input({ statuses: new Map([["gw-lab", "connecting"]]) }))
    expect(entry.buttons).toEqual(["remove"])
  })

  it("shows a press under way with no buttons, and nothing of a refusal on the row after", () => {
    const [, busy] = sshHostRows(
      input({ runs: new Map([["pi", { kind: "running", action: "add" }]]) }),
    )
    expect(busy).toMatchObject({ said: "Installing Nessa…", buttons: [], busy: "add" })
    const [, failed] = sshHostRows(
      input({
        runs: new Map([
          [
            "pi",
            {
              kind: "failed",
              action: "add",
              code: "unsupported_platform",
              detail: "musl is not supported",
            },
          ],
        ]),
      }),
    )
    expect(failed).toMatchObject({ said: "Not added", buttons: ["add"] })
    expect(JSON.stringify(failed)).not.toContain("musl")
  })

  it("lists a host added but gone from the config after the config's own", () => {
    const rows = sshHostRows(input({ listing: [{ name: "pi" }] }))
    expect(rows.map((row) => row.alias)).toEqual(["pi", "lab"])
    expect(rows[1].added).toBe(true)
  })
})

describe("forward reports", () => {
  it("takes the later report of one forward, and a later forward over an earlier one", () => {
    expect(newerForward(forward({ seq: 2 }), forward({ seq: 1 })).seq).toBe(2)
    expect(
      newerForward(forward({ seq: 1, phase: "starting" }), forward({ seq: 2 })).phase,
    ).toBe("up")
    expect(
      newerForward(
        forward({ forward: 1, seq: 9, phase: "removing", generation: 5 }),
        forward({ forward: 2, seq: 1, phase: "up", generation: 1 }),
      ).phase,
    ).toBe("up")
    expect(
      newerForward(
        forward({ forward: 2, seq: 1, phase: "up", generation: 1 }),
        forward({ forward: 1, seq: 9, phase: "removed", generation: 5 }),
      ).phase,
    ).toBe("up")
    const reports = new Map([["gw-lab", forward({ phase: "up", seq: 3 })]])
    expect(
      heldForwards(reports, [forward({ phase: "starting", seq: 3 })]).get("gw-lab")
        ?.phase,
    ).toBe("up")
    expect(
      heldForwards(reports, [forward({ phase: "starting", seq: 4 })]).get("gw-lab")
        ?.phase,
    ).toBe("starting")
    expect(heldForwards(reports, []).size).toBe(0)
  })
})

describe("versions and receipts", () => {
  it("orders releases by number, a pre-release before its release", () => {
    expect(olderVersion("0.2.1", "0.2.2")).toBe(true)
    expect(olderVersion("0.10.0", "0.9.9")).toBe(false)
    expect(olderVersion("0.2.2", "0.2.2")).toBe(false)
    expect(olderVersion("0.2.2-rc.1", "0.2.2")).toBe(true)
    expect(olderVersion("dev", "0.2.2")).toBe(false)
  })

  it("reads host list receipts and refusals", () => {
    expect(
      readHostListing({
        hosts: [
          { name: "lab", resolves: "lab.example.com" },
          { name: "" },
          { name: "pi", resolves: null },
        ],
      }),
    ).toEqual([{ name: "lab", resolves: "lab.example.com" }, { name: "pi" }])
    expect(readHostListing("nope")).toEqual([])
    expect(refusalOf({ ok: true })).toBeUndefined()
    expect(refusalOf({ ok: false, refusal: "unsupported_libc", detail: "musl" })).toEqual(
      {
        code: "unsupported_libc",
        text: "musl",
      },
    )
    expect(refusalOf({ ok: false, refusal: "unreachable" })).toEqual({
      code: "unreachable",
      text: "unreachable",
    })
    expect(
      failureNote({
        alias: "pi",
        action: "add",
        code: "unsupported_platform",
        detail: "musl",
      }),
    ).toEqual({
      key: "ssh-host:pi:add",
      title: "Couldn’t add pi",
      body: "Not supported.",
      details: "musl",
    })
    expect(
      failureNote({ alias: "lab", action: "update", code: "locked", detail: "held" }),
    ).toEqual({
      key: "ssh-host:lab:update",
      title: "Couldn’t update lab",
      details: "held",
    })
  })
})

describe("words for what the host CLI refused", () => {
  it("name only refusal codes the CLI can send", () => {
    const causes = readFileSync(
      new URL("../../../../crates/nessa-host-core/src/client/cause.rs", import.meta.url),
      "utf8",
    )
    for (const code of Object.keys(refusalWords))
      expect(causes, code).toContain(`=> "${code}"`)
  })

  it("quote a host name that is not one plain shell word", () => {
    expect(shellWord("gpu-box.internal")).toBe("gpu-box.internal")
    expect(shellWord("my box")).toBe("'my box'")
    expect(
      sshHostRows({
        listing: [{ name: "-oProxyCommand=x" }],
        registrations: [],
        forwards: new Map(),
        statuses: new Map(),
        runs: new Map([
          [
            "-oProxyCommand=x",
            { kind: "failed", action: "add", code: "needs_interactive_auth", detail: "" },
          ],
        ]),
      })[0]?.command,
    ).toBe("ssh -- -oProxyCommand=x")
    expect(shellWord("a'b;rm")).toBe("'a'\\''b;rm'")
  })
})

describe("a host not added yet that needs sign-in", () => {
  it("offers its ssh command", () => {
    const rows = sshHostRows({
      listing: [{ name: "fresh" }],
      registrations: [],
      forwards: new Map(),
      statuses: new Map(),
      runs: new Map([
        [
          "fresh",
          {
            kind: "failed",
            action: "add",
            code: "needs_interactive_auth",
            detail: "auth",
          },
        ],
      ]),
    })
    expect(rows[0]).toMatchObject({
      state: "notAdded",
      command: "ssh fresh",
      afterSignIn: "add",
    })
  })
})
