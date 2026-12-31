// @vitest-environment jsdom
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest"
import type { GithubFeedComment } from "@nessa/client/internal"
import { DictationProvider } from "../../dictation"
import { sampleDictation } from "../../../dictation/fixture/sample-dictation"
import { settle } from "../../workspace/testing"
import type { GithubFeedGateway } from "../adapters/github-feed-gateway"
import type { GithubIssueItem } from "../model/github-issues-model"
import { GithubActivity } from "./github-activity"
import { GithubFeedProvider } from "./github-issues-context"

const NOW = 1_760_000_000_000

function makeIssue(number: number): GithubIssueItem {
  return {
    kind: "issue",
    key: `nessalabs/nessa-agent#${number}`,
    fullRepo: "nessalabs/nessa-agent",
    repo: "nessa-agent",
    number,
    title: `Issue ${number}`,
    state: "open",
    open: true,
    author: "maya",
    assignee: null,
    labels: [],
    comments: 1,
    linkedPr: null,
    createdAtMs: NOW - 60_000,
    updatedAtMs: NOW - 30_000,
    url: `https://github.com/nessalabs/nessa-agent/issues/${number}`,
  }
}

function makeComment(id: number, body: string, likesCount = 0): GithubFeedComment {
  return {
    id,
    author: "alex",
    body,
    createdAtMs: NOW - 20_000,
    updatedAtMs: NOW - 20_000,
    url: `https://github.com/nessalabs/nessa-agent/issues/1#issuecomment-${id}`,
    likesCount,
  }
}

describe("GithubActivity", () => {
  let host: HTMLDivElement
  let root: Root

  beforeEach(() => {
    ;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT =
      true
    host = document.createElement("div")
    document.body.appendChild(host)
    root = createRoot(host)
  })

  afterEach(async () => {
    await act(async () => {
      root.unmount()
    })
    host.remove()
  })

  it("toggles like and unlike without double-incrementing pre-existing reactions", async () => {
    const reactComment = vi
      .fn<NonNullable<GithubFeedGateway["reactComment"]>>()
      .mockResolvedValueOnce({ ok: true, id: 501, content: "+1", created: false })
      .mockResolvedValueOnce({ ok: true, id: 502, content: "+1", created: true })
    const unreactComment = vi
      .fn<NonNullable<GithubFeedGateway["unreactComment"]>>()
      .mockResolvedValue({ ok: true, removed: true })
    const gateway: GithubFeedGateway = {
      read: vi.fn(),
      readComments: vi.fn().mockResolvedValue({
        ok: true,
        comments: [makeComment(10, "Looks good", 1)],
        truncated: false,
      }),
      reactComment,
      unreactComment,
    }

    await act(async () => {
      root.render(
        <GithubFeedProvider gateway={gateway} openUrl={vi.fn()}>
          <GithubActivity item={makeIssue(1)} viewerLogin="maya" nowMs={NOW} />
        </GithubFeedProvider>,
      )
    })

    const likeBtn = () => {
      const btn = host.querySelector<HTMLButtonElement>(".gh-act-like")
      if (!btn) throw new Error("missing like button")
      return btn
    }
    expect(likeBtn().textContent).toBe("1")

    await act(async () => {
      likeBtn().click()
    })
    expect(reactComment).toHaveBeenCalledWith("nessalabs/nessa-agent", 1, 10, "+1")
    expect(likeBtn().textContent).toBe("1")
    expect(likeBtn().getAttribute("aria-pressed")).toBe("true")

    await act(async () => {
      likeBtn().click()
    })
    expect(unreactComment).toHaveBeenCalledWith("nessalabs/nessa-agent", 1, 10, 501)
    expect(likeBtn().textContent).toBe("")
    expect(likeBtn().getAttribute("aria-pressed")).toBe("false")

    await act(async () => {
      likeBtn().click()
    })
    expect(likeBtn().textContent).toBe("1")
  })

  it("discards in-flight addComment results after switching to another item", async () => {
    let resolveAdd!: (value: { ok: true; comment: GithubFeedComment }) => void
    const addComment = vi
      .fn<NonNullable<GithubFeedGateway["addComment"]>>()
      .mockImplementation(
        () =>
          new Promise((resolve) => {
            resolveAdd = resolve
          }),
      )
    const gateway: GithubFeedGateway = {
      read: vi.fn(),
      readComments: vi.fn().mockResolvedValue({
        ok: true,
        comments: [],
        truncated: false,
      }),
      addComment,
    }

    await act(async () => {
      root.render(
        <GithubFeedProvider gateway={gateway} openUrl={vi.fn()}>
          <GithubActivity item={makeIssue(1)} viewerLogin="maya" nowMs={NOW} />
        </GithubFeedProvider>,
      )
    })

    const input = host.querySelector<HTMLInputElement>(
      "input[aria-label='Leave a comment']",
    )
    const form = host.querySelector<HTMLFormElement>("form.gh-act-composer")
    const setValue = Object.getOwnPropertyDescriptor(
      HTMLInputElement.prototype,
      "value",
    )?.set
    if (!input || !form || !setValue) throw new Error("missing composer")

    await act(async () => {
      setValue.call(input, "Comment on issue 1")
      input.dispatchEvent(new Event("input", { bubbles: true }))
    })
    await act(async () => {
      form.dispatchEvent(new Event("submit", { bubbles: true, cancelable: true }))
    })
    expect(addComment).toHaveBeenCalledWith(
      "nessalabs/nessa-agent",
      1,
      "Comment on issue 1",
    )

    await act(async () => {
      root.render(
        <GithubFeedProvider gateway={gateway} openUrl={vi.fn()}>
          <GithubActivity item={makeIssue(2)} viewerLogin="maya" nowMs={NOW} />
        </GithubFeedProvider>,
      )
    })

    await act(async () => {
      resolveAdd({ ok: true, comment: makeComment(99, "Leaked comment from issue 1") })
    })

    expect(host.textContent).not.toContain("Leaked comment from issue 1")
  })

  it("[DICTATE-005|unit|words-land-in-the-box] keeps spoken words past GitHub's limit, and says so instead of posting them", async () => {
    const addComment = vi.fn<NonNullable<GithubFeedGateway["addComment"]>>()
    const gateway: GithubFeedGateway = {
      read: vi.fn(),
      readComments: vi
        .fn()
        .mockResolvedValue({ ok: true, comments: [], truncated: false }),
      addComment,
    }
    await act(async () => {
      root.render(
        <DictationProvider dictation={sampleDictation({ says: "x".repeat(8193) })}>
          <GithubFeedProvider gateway={gateway} openUrl={vi.fn()}>
            <GithubActivity item={makeIssue(1)} viewerLogin="maya" nowMs={NOW} />
          </GithubFeedProvider>
        </DictationProvider>,
      )
    })
    const press = async () => {
      await act(async () =>
        host.querySelector<HTMLButtonElement>("[data-speak]")?.click(),
      )
      await act(async () => settle(5))
    }
    await act(async () => settle(5))
    await press()
    await press()
    expect(host.querySelector("input")?.value).toHaveLength(8193)
    await act(async () => host.querySelector("form")?.requestSubmit())
    expect(addComment).not.toHaveBeenCalled()
    expect(host.textContent).toContain("This comment is 1 character too long.")
  })
})
