// @vitest-environment jsdom
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest"
import { ClockProvider } from "../../../clock"
import { fromGatewayFeed } from "../model/github-issues-model"
import type { GithubFeedGateway } from "../adapters/github-feed-gateway"
import { GithubFeedProvider } from "./github-issues-context"
import GithubIssuesView from "./github-issues-view"

const fixedNow = 1_797_126_000_000
const hour = 3_600_000

const feedData = fromGatewayFeed({
  viewerLogin: "saurav",
  repositories: ["nessalabs/pulse", "nessalabs/nessa-agent"],
  issues: [
    {
      number: 142,
      repository: "nessalabs/pulse",
      title: "Health plugin crashes when sensor stream reconnects",
      state: "open",
      labels: ["bug", "performance"],
      assignee: "saurav",
      author: "maya",
      comments: 6,
      linkedPr: "nessalabs/pulse#21",
      createdAtMs: fixedNow - 30 * hour,
      updatedAtMs: fixedNow - 2 * hour,
      url: "https://github.com/nessalabs/pulse/issues/142",
    },
    {
      number: 98,
      repository: "nessalabs/pulse",
      title: "Device heartbeat drops after VPN switch",
      state: "closed",
      labels: ["bug"],
      assignee: "saurav",
      author: "saurav",
      comments: 9,
      createdAtMs: fixedNow - 600 * hour,
      updatedAtMs: fixedNow - 72 * hour,
      url: "https://github.com/nessalabs/pulse/issues/98",
    },
  ],
  pullRequests: [
    {
      number: 21,
      repository: "nessalabs/pulse",
      title: "Feature/health plugin",
      state: "open",
      review: "required",
      reviewers: ["saurav", "maya"],
      checks: "fail",
      checkRuns: [
        { name: "Build", status: "pass", detail: "Successful", durationSeconds: 72 },
        {
          name: "Unit tests",
          status: "fail",
          detail: "2 failed · spec.ts",
          durationSeconds: 123,
        },
      ],
      author: "ava",
      branch: "feature/health-plugin",
      base: "main",
      additions: 13756,
      deletions: 355,
      linkedIssue: 142,
      hasConflicts: true,
      comments: 11,
      labels: ["plugin"],
      createdAtMs: fixedNow - 30 * hour,
      updatedAtMs: fixedNow - hour,
      url: "https://github.com/nessalabs/pulse/pull/21",
    },
  ],
  moreIssuesIn: [],
  morePullRequestsIn: [],
  fetchedAtMs: fixedNow,
})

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
})

async function renderView(gateway?: GithubFeedGateway) {
  await act(async () => {
    root.render(
      <ClockProvider now={() => fixedNow} elapsed={() => 0}>
        <GithubFeedProvider gateway={gateway}>
          <GithubIssuesView initialData={gateway ? undefined : feedData} />
        </GithubFeedProvider>
      </ClockProvider>,
    )
  })
}

function buttonWithText(pattern: RegExp): HTMLButtonElement {
  const found = [...host.querySelectorAll("button")].find((btn) =>
    pattern.test(btn.textContent ?? ""),
  )
  if (!found) throw new Error(`No button matching ${pattern}`)
  return found
}

describe("GithubIssuesView", () => {
  it("switches between Issues and Pull requests and reveals closed issues", async () => {
    await renderView()

    expect(host.querySelector("h1")?.textContent).toBe("Issues")
    expect(host.textContent).toContain(
      "Health plugin crashes when sensor stream reconnects",
    )
    expect(host.textContent).not.toContain("Device heartbeat drops after VPN switch")

    await act(async () => {
      buttonWithText(/Show 1 closed/i).click()
    })
    expect(host.textContent).toContain("Device heartbeat drops after VPN switch")

    await act(async () => {
      buttonWithText(/Pull requests/i).click()
    })
    expect(host.querySelector("h1")?.textContent).toBe("Pull requests")
    expect(host.textContent).toContain("Feature/health plugin")
    expect(host.querySelector('[aria-label="Review state"]')).not.toBeNull()
  })

  it("opens the merge status popover with conflicts and failing checks", async () => {
    await renderView()
    await act(async () => {
      buttonWithText(/Pull requests/i).click()
    })
    const statusBtn = host.querySelector<HTMLButtonElement>(".gh-ckbtn")
    expect(statusBtn).not.toBeNull()
    await act(async () => {
      statusBtn?.click()
    })

    const dialog = host.querySelector('[role="dialog"][aria-label="Merge status"]')
    expect(dialog).not.toBeNull()
    expect(dialog?.textContent).toContain("Conflicts with main")
    expect(dialog?.textContent).toContain("Unit tests")
  })

  it("opens the detail modal, renders Linear-style Activity comments, and jumps to linked PR", async () => {
    const readComments = vi.fn().mockResolvedValue({
      ok: true,
      comments: [
        {
          id: 1,
          author: "vercel",
          body: "**Make your repository public.** See [click here](https://vercel.com).",
          createdAtMs: fixedNow - 10 * hour,
          updatedAtMs: fixedNow - 10 * hour,
          url: "https://github.com/nessalabs/pulse/issues/142#issuecomment-1",
        },
      ],
      truncated: false,
    })
    const readDescription = vi.fn().mockResolvedValue({
      ok: true,
      description: { body: "Re-subscribes twice on reconnect.", truncated: true },
    })
    const gateway: GithubFeedGateway = {
      read: vi.fn().mockResolvedValue({ ok: true, data: feedData }),
      readComments,
      readDescription,
    }
    await renderView(gateway)
    await act(async () => {
      await Promise.resolve()
    })

    const row = host.querySelector<HTMLElement>(".gh-row")
    expect(row).not.toBeNull()
    await act(async () => {
      row?.click()
    })
    await act(async () => {
      await Promise.resolve()
    })

    const modal = document.body.querySelector('[role="dialog"][aria-modal="true"]')
    expect(modal).not.toBeNull()
    expect(readDescription).toHaveBeenCalledWith("nessalabs/pulse", 142)
    expect(modal?.textContent).toContain("Re-subscribes twice on reconnect.")
    expect(modal?.textContent).toContain("Read it on GitHub")
    expect(modal?.textContent).toContain("Activity")
    expect(modal?.textContent).toContain("vercel")
    expect(modal?.textContent).toContain("Make your repository public.")

    const jumpBtn = modal?.querySelector<HTMLButtonElement>(".gh-link")
    expect(jumpBtn).not.toBeNull()
    await act(async () => {
      jumpBtn?.click()
    })
    const jumpedModal = document.body.querySelector('[role="dialog"][aria-modal="true"]')
    expect(jumpedModal?.textContent).toContain("feature/health-plugin")
  })
  it("replaces the pull request with its code, says why it can't be read, and comes back", async () => {
    let reachable = false
    const readPullFiles = vi.fn(async () =>
      reachable
        ? {
            ok: true as const,
            read: {
              head: "h",
              base: "main",
              files: [],
              lines: { additions: 0, deletions: 0 },
              complete: true,
            },
          }
        : { ok: false as const, sentence: "Couldn’t reach GitHub." },
    )
    await renderView({
      peek: () => feedData,
      read: vi.fn().mockResolvedValue({ ok: true, data: feedData }),
      readPullFiles,
    })
    await act(async () => buttonWithText(/^Pull requests/).click())
    const row = [...host.querySelectorAll<HTMLElement>(".gh-title")].find((each) =>
      each.textContent?.includes("Feature/health plugin"),
    )
    await act(async () => row?.click())
    const seeCode = () => document.body.querySelector<HTMLButtonElement>(".gh-code")
    expect(seeCode()?.textContent).toContain("+13,756")

    await act(async () => seeCode()?.click())
    expect((readPullFiles.mock.lastCall as unknown[] | undefined)?.slice(0, 2)).toEqual([
      "nessalabs/pulse",
      21,
    ])
    expect(seeCode()).toBeNull()
    expect(document.body.textContent).toContain("Couldn’t reach GitHub.")

    reachable = true
    const again = [...document.body.querySelectorAll("button")].find(
      (each) => each.textContent === "Try again",
    )
    await act(async () => again?.click())
    expect(document.body.textContent).toContain("This pull request changes no files.")

    await act(async () => {
      document.activeElement?.dispatchEvent(
        new KeyboardEvent("keydown", { key: "Escape", bubbles: true, cancelable: true }),
      )
    })
    expect(document.body.textContent).not.toContain("changes no files")
    expect(document.activeElement).toBe(seeCode())
  })

  it("names the repositories whose open issues are not all shown", async () => {
    const data = { ...feedData, moreIssuesIn: ["nessalabs/nessa-agent"] }
    await renderView({ read: vi.fn().mockResolvedValue({ ok: true, data }) })
    await act(async () => {
      await Promise.resolve()
    })
    expect(host.textContent).toContain("Open the rest on GitHub")
    await act(async () => {
      buttonWithText(/Pull requests/i).click()
    })
    expect(host.textContent).not.toContain("are on GitHub")
  })

  it("says why a description could not be read, and that there is none", async () => {
    const readDescription = vi
      .fn()
      .mockResolvedValueOnce({ ok: false, sentence: "Couldn’t reach GitHub." })
      .mockResolvedValue({ ok: true, description: { body: "", truncated: false } })
    await renderView({
      read: vi.fn().mockResolvedValue({ ok: true, data: feedData }),
      readDescription,
    })
    await act(async () => {
      await Promise.resolve()
    })
    for (const said of ["Couldn’t reach GitHub.", "No description."]) {
      await act(async () => {
        host.querySelector<HTMLElement>(".gh-row")?.click()
      })
      const modal = document.body.querySelector('[role="dialog"][aria-modal="true"]')
      expect(modal?.textContent).toContain(said)
      await act(async () => {
        modal?.querySelector<HTMLButtonElement>('[aria-label="Close"]')?.click()
      })
    }
  })
})
