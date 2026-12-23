// @vitest-environment jsdom
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest"
import {
  NessaCloudAccountError,
  NessaRpcError,
  type NessaCloudProvider as ProviderId,
  type NessaCloudStatus,
} from "@nessa/client/internal"
import type { NessaCloudGateway } from "../adapters/nessa-cloud-gateway"
import {
  NessaCloudRow,
  useNessaCloudConnection,
  type NessaCloudConnection,
} from "./nessa-cloud-row"
import { NessaCloudProvider } from "./settings-wiring"

let root: Root
let host: HTMLDivElement

beforeEach(() => {
  ;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true
  host = document.createElement("div")
  document.body.append(host)
  root = createRoot(host)
})

afterEach(async () => {
  await act(async () => root.unmount())
  host.remove()
  vi.useRealTimers()
})

const enrollUrl = (provider: ProviderId) =>
  `https://cloud.nessalabs.ai/desktop/enroll?state=s123&provider=${provider}`

function makeFixture(reads: NessaCloudStatus[]) {
  const calls: string[] = []
  let current: NessaCloudStatus = { state: "disconnected" }
  const gateway: NessaCloudGateway = {
    read: async () => {
      calls.push("read")
      current = reads.shift() ?? current
      return current
    },
    signIn: async (provider) => {
      calls.push(`signIn:${provider ?? "none"}`)
      const chosen = provider ?? "google"
      current = {
        state: "disconnected",
        signIn: {
          state: "waiting",
          url: enrollUrl(chosen),
          provider: chosen,
        },
      }
      return current
    },
    cancelSignIn: async () => {
      calls.push("cancel")
      current = { state: "disconnected" }
      return current
    },
    disconnect: async () => {
      calls.push("disconnect")
      current = { state: "disconnected" }
      return current
    },
    open: (url) => calls.push(`open:${url}`),
    pollMs: 2000,
  }
  return {
    gateway,
    calls,
    pushRead: (next: NessaCloudStatus) => {
      reads.push(next)
    },
  }
}

const rowText = () =>
  host.querySelector('[data-setting="nessa-cloud"]')?.textContent ?? ""

const findButton = (selector: string) =>
  document.querySelector<HTMLButtonElement>(selector)

describe("NessaCloudRow and native sign-in modal", () => {
  it("[NCLOUD-003|test|modal-launches-provider-in-external-browser] opens native Nessa modal with Google, Apple, GitHub, and email and launches chosen provider in external browser", async () => {
    const { gateway, calls } = makeFixture([{ state: "disconnected" }])
    await act(async () =>
      root.render(
        <NessaCloudProvider gateway={gateway}>
          <NessaCloudRow />
        </NessaCloudProvider>,
      ),
    )

    expect(rowText()).toContain("Nessa Cloud")
    expect(document.querySelector('[data-nessa-cloud="dialog"]')).toBeNull()

    await act(async () => {
      findButton('[data-nessa-cloud="sign-in"]')?.click()
    })

    expect(document.querySelector('[data-nessa-cloud="dialog"]')).not.toBeNull()
    expect(findButton('[data-nessa-cloud-provider="google"]')?.textContent).toContain(
      "Continue with Google",
    )
    expect(findButton('[data-nessa-cloud-provider="apple"]')?.textContent).toContain(
      "Continue with Apple",
    )
    expect(findButton('[data-nessa-cloud-provider="github"]')?.textContent).toContain(
      "Continue with GitHub",
    )
    expect(findButton('[data-nessa-cloud-provider="email"]')?.textContent).toContain(
      "Continue with email",
    )

    await act(async () => {
      findButton('[data-nessa-cloud-provider="google"]')?.click()
    })

    expect(calls).toEqual(["read", "signIn:google", `open:${enrollUrl("google")}`])
    expect(document.querySelector('[data-nessa-cloud="waiting"]')?.textContent).toContain(
      "Finish signing in with Google",
    )
    expect(rowText()).toContain("Finish signing in with Google in your browser.")

    await act(async () => {
      findButton('[data-nessa-cloud="reopen"]')?.click()
    })
    expect(calls.at(-1)).toBe(`open:${enrollUrl("google")}`)

    await act(async () => {
      findButton('[data-nessa-cloud="switch-method"]')?.click()
    })
    expect(calls.at(-1)).toBe("cancel")
    expect(document.querySelector('[data-nessa-cloud="providers"]')).not.toBeNull()
  })

  it("[NCLOUD-003|test|waiting-polls-to-connected-and-disconnects] polls while waiting, auto-closes modal when connected, and disconnects cleanly", async () => {
    vi.useFakeTimers()
    const { gateway, calls, pushRead } = makeFixture([{ state: "disconnected" }])
    await act(async () =>
      root.render(
        <NessaCloudProvider gateway={gateway}>
          <NessaCloudRow />
        </NessaCloudProvider>,
      ),
    )

    await act(async () => {
      findButton('[data-nessa-cloud="sign-in"]')?.click()
    })
    await act(async () => {
      findButton('[data-nessa-cloud-provider="github"]')?.click()
    })
    expect(document.querySelector('[data-nessa-cloud="waiting"]')).not.toBeNull()

    pushRead({
      state: "connected",
      account: {
        userId: "user_99",
        username: "octo",
        email: "octo@example.com",
        tier: "max",
        expiresAt: 1_900_000_000,
      },
    })

    await act(async () => {
      await vi.advanceTimersByTimeAsync(2000)
    })

    expect(document.querySelector('[data-nessa-cloud="dialog"]')).toBeNull()
    expect(rowText()).toContain("Connected as octo")
    expect(findButton('[data-nessa-cloud="disconnect"]')).not.toBeNull()

    await act(async () => {
      findButton('[data-nessa-cloud="disconnect"]')?.click()
    })
    expect(calls.at(-1)).toBe("disconnect")
    expect(findButton('[data-nessa-cloud="sign-in"]')).not.toBeNull()
  })

  it("surfaces redacted refusal copy when sign-in is refused by the gateway", async () => {
    const gateway: NessaCloudGateway = {
      read: async () => ({ state: "disconnected" }),
      signIn: async () => {
        throw new NessaCloudAccountError(
          new NessaRpcError("nessa_cloud_callback_unavailable", "raw"),
        )
      },
      cancelSignIn: async () => ({ state: "disconnected" }),
      disconnect: async () => ({ state: "disconnected" }),
      open: vi.fn(),
      pollMs: 2000,
    }
    await act(async () =>
      root.render(
        <NessaCloudProvider gateway={gateway}>
          <NessaCloudRow />
        </NessaCloudProvider>,
      ),
    )
    await act(async () => {
      findButton('[data-nessa-cloud="sign-in"]')?.click()
    })
    await act(async () => {
      findButton('[data-nessa-cloud-provider="apple"]')?.click()
    })
    expect(
      document.querySelector('[data-nessa-cloud="dialog-error"]')?.textContent,
    ).toContain("local sign-in callback")
  })

  it.each([
    ["nessa_cloud_storage_unavailable", "7K2M-Q4RT-9XWB"],
    ["internal_error", "7K2M-Q4RT-9XWB"],
    ["forbidden", undefined],
    ["nessa_cloud_not_configured", undefined],
  ])(
    "[DEVRUN-008|test|sign-in] shows a code in the dialog and the row for an outage only: %s",
    async (code, shown) => {
      const refuse = async () => {
        throw new NessaCloudAccountError(
          new NessaRpcError(code, "raw", undefined, "7K2MQ4RT9XWB"),
        )
      }
      const gateway: NessaCloudGateway = {
        read: async () => ({ state: "disconnected" }),
        signIn: refuse,
        cancelSignIn: async () => ({ state: "disconnected" }),
        disconnect: async () => ({ state: "disconnected" }),
        open: vi.fn(),
        pollMs: 2000,
      }
      const codes = () =>
        [...document.querySelectorAll(".cloud-error-code code")].map(
          (each) => each.textContent,
        )
      await act(async () =>
        root.render(
          <NessaCloudProvider gateway={gateway}>
            <NessaCloudRow />
          </NessaCloudProvider>,
        ),
      )
      await act(async () => findButton('[data-nessa-cloud="sign-in"]')?.click())
      expect(codes()).toEqual([])
      await act(async () => findButton('[data-nessa-cloud-provider="apple"]')?.click())
      expect(codes()).toEqual(shown ? [shown] : [])
      await act(async () =>
        document.dispatchEvent(
          new KeyboardEvent("keydown", { key: "Escape", bubbles: true }),
        ),
      )
      expect(document.querySelector('[data-nessa-cloud="dialog"]')).toBeNull()
      expect(codes()).toEqual(shown ? [shown] : [])
    },
  )

  it("[DEVRUN-008|test|sign-in-ended] shows the code of a sign-in that failed after the browser opened, until it is read as gone", async () => {
    const read = vi
      .fn<NessaCloudGateway["read"]>()
      .mockResolvedValueOnce({
        state: "disconnected",
        signIn: {
          state: "failed",
          cause: "nessa_cloud_storage_unavailable",
          runId: "7K2MQ4RT9XWB",
        },
      })
      .mockResolvedValue({ state: "locked" })
    const gateway: NessaCloudGateway = {
      read,
      signIn: vi.fn(),
      cancelSignIn: vi.fn(),
      disconnect: vi.fn(),
      open: vi.fn(),
      pollMs: 2000,
    }
    let cloud: NessaCloudConnection | undefined
    function Reader() {
      cloud = useNessaCloudConnection()
      return null
    }
    await act(async () =>
      root.render(
        <NessaCloudProvider gateway={gateway}>
          <Reader />
        </NessaCloudProvider>,
      ),
    )
    expect(cloud?.error.runId).toBe("7K2MQ4RT9XWB")
    expect(cloud?.error.text).not.toBe("")
    await act(async () => cloud?.reread())
    expect(cloud?.status?.state).toBe("locked")
    expect(cloud?.error).toEqual({ text: "" })
  })

  it("coalesces back-to-back clicks and skips polls while an action is in flight", async () => {
    vi.useFakeTimers()
    let resolveSignIn: ((status: NessaCloudStatus) => void) | undefined
    const calls: string[] = []
    const gateway: NessaCloudGateway = {
      read: async () => {
        calls.push("read")
        return { state: "disconnected" }
      },
      signIn: (provider) => {
        calls.push(`signIn:${provider ?? "none"}`)
        return new Promise<NessaCloudStatus>((resolve) => {
          resolveSignIn = resolve
        })
      },
      cancelSignIn: async () => ({ state: "disconnected" }),
      disconnect: async () => ({ state: "disconnected" }),
      open: (url) => calls.push(`open:${url}`),
      pollMs: 2000,
    }

    await act(async () =>
      root.render(
        <NessaCloudProvider gateway={gateway}>
          <NessaCloudRow />
        </NessaCloudProvider>,
      ),
    )
    await act(async () => {
      findButton('[data-nessa-cloud="sign-in"]')?.click()
    })
    await act(async () => {
      const button = findButton('[data-nessa-cloud-provider="google"]')
      button?.click()
      button?.click()
    })
    expect(calls).toEqual(["read", "signIn:google"])

    await act(async () => {
      resolveSignIn?.({
        state: "disconnected",
        signIn: {
          state: "waiting",
          url: enrollUrl("google"),
          provider: "google",
        },
      })
    })
    expect(calls).toEqual(["read", "signIn:google", `open:${enrollUrl("google")}`])
  })

  it("does not launch the browser if unmounted or if the gateway owner changes while signIn is in flight", async () => {
    let resolveFirst: ((status: NessaCloudStatus) => void) | undefined
    const opened: string[] = []
    let secondReads = 0
    const firstGateway: NessaCloudGateway = {
      read: async () => ({ state: "disconnected" }),
      signIn: () =>
        new Promise<NessaCloudStatus>((resolve) => {
          resolveFirst = resolve
        }),
      cancelSignIn: async () => ({ state: "disconnected" }),
      disconnect: async () => ({ state: "disconnected" }),
      open: (url) => opened.push(`first:${url}`),
      pollMs: 2000,
    }
    const secondGateway: NessaCloudGateway = {
      read: async () => {
        secondReads += 1
        return { state: "disconnected" }
      },
      signIn: async () => ({ state: "disconnected" }),
      cancelSignIn: async () => ({ state: "disconnected" }),
      disconnect: async () => ({ state: "disconnected" }),
      open: (url) => opened.push(`second:${url}`),
      pollMs: 2000,
    }

    await act(async () =>
      root.render(
        <NessaCloudProvider gateway={firstGateway}>
          <NessaCloudRow />
        </NessaCloudProvider>,
      ),
    )
    await act(async () => {
      findButton('[data-nessa-cloud="sign-in"]')?.click()
    })
    await act(async () => {
      findButton('[data-nessa-cloud-provider="google"]')?.click()
    })

    await act(async () =>
      root.render(
        <NessaCloudProvider gateway={secondGateway}>
          <NessaCloudRow />
        </NessaCloudProvider>,
      ),
    )
    expect(secondReads).toBe(1)
    expect(findButton('[data-nessa-cloud="sign-in"]')?.disabled).toBe(false)

    await act(async () => {
      resolveFirst?.({
        state: "disconnected",
        signIn: {
          state: "waiting",
          url: enrollUrl("google"),
          provider: "google",
        },
      })
    })
    expect(opened).toEqual([])
    expect(findButton('[data-nessa-cloud="sign-in"]')?.disabled).toBe(false)
  })

  it("keeps polling alive when an action supersedes an in-flight read", async () => {
    vi.useFakeTimers()
    let resolveSlowRead: ((status: NessaCloudStatus) => void) | undefined
    let readCount = 0
    const gateway: NessaCloudGateway = {
      read: () => {
        readCount += 1
        if (readCount === 1) {
          return Promise.resolve({ state: "disconnected" })
        }
        if (readCount === 2) {
          return new Promise<NessaCloudStatus>((resolve) => {
            resolveSlowRead = resolve
          })
        }
        return Promise.resolve({
          state: "connected",
          account: {
            userId: "user_after_overlap",
            username: "octo",
            tier: "pro",
            expiresAt: 1_900_000_000,
          },
        })
      },
      signIn: async (provider) => ({
        state: "disconnected",
        signIn: {
          state: "waiting",
          url: enrollUrl(provider ?? "google"),
          provider: provider ?? "google",
        },
      }),
      cancelSignIn: async () => ({ state: "disconnected" }),
      disconnect: async () => ({ state: "disconnected" }),
      open: () => undefined,
      pollMs: 2000,
    }

    await act(async () =>
      root.render(
        <NessaCloudProvider gateway={gateway}>
          <NessaCloudRow />
        </NessaCloudProvider>,
      ),
    )
    await act(async () => {
      findButton('[data-nessa-cloud="sign-in"]')?.click()
    })
    await act(async () => {
      findButton('[data-nessa-cloud-provider="google"]')?.click()
    })

    await act(async () => {
      await vi.advanceTimersByTimeAsync(2000)
    })
    expect(readCount).toBe(2)

    await act(async () => {
      findButton('[data-nessa-cloud="switch-method"]')?.click()
    })
    await act(async () => {
      resolveSlowRead?.({
        state: "disconnected",
        signIn: {
          state: "waiting",
          url: enrollUrl("google"),
          provider: "google",
        },
      })
    })
    await act(async () => {
      findButton('[data-nessa-cloud-provider="github"]')?.click()
    })
    await act(async () => {
      await vi.advanceTimersByTimeAsync(2000)
    })
    expect(readCount).toBe(3)
    expect(rowText()).toContain("Connected as octo")
  })
})

describe("NessaCloudRow device list line", () => {
  it("[NINTRO-006|test|nessa-cloud-directory-line] says one line for each directory state, and nothing while pending or unsaid", async () => {
    const account = {
      userId: "user_99",
      username: "octo",
      email: "octo@example.com",
      tier: "max" as const,
      expiresAt: 1_900_000_000,
    }
    const cases: [NessaCloudStatus, string | null][] = [
      [
        { state: "connected", account, directory: { state: "listed", listedAtMs: 1 } },
        null,
      ],
      [
        {
          state: "connected",
          account,
          directory: { state: "notListed", reason: "linkingOff" },
        },
        null,
      ],
      [
        {
          state: "connected",
          account,
          directory: { state: "notListed", reason: "noRelay" },
        },
        null,
      ],
      [
        {
          state: "connected",
          account,
          directory: { state: "notListed", reason: "failed" },
        },
        "Couldn’t list this Mac. Nessa will try again.",
      ],
      [
        {
          state: "connected",
          account,
          directory: { state: "notListed", reason: "pending" },
        },
        null,
      ],
      [{ state: "connected", account }, null],
      [{ state: "disconnected" }, null],
    ]
    for (const [index, [status, line]] of cases.entries()) {
      const { gateway } = makeFixture([status])
      await act(async () =>
        root.render(
          <NessaCloudProvider key={index} gateway={gateway}>
            <NessaCloudRow />
          </NessaCloudProvider>,
        ),
      )
      await act(async () => {})
      expect(
        host.querySelector("[data-nessa-cloud-directory]")?.textContent ?? null,
        JSON.stringify(status),
      ).toBe(line)
    }
  })
})
