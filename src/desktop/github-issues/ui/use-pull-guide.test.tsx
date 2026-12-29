// @vitest-environment jsdom
import { act } from "react"
import { createRoot } from "react-dom/client"
import { expect, it, vi } from "vitest"
import type { GithubFeedGateway } from "../adapters/github-feed-gateway"
import type { GithubPullItem } from "../model/github-issues-model"
import type { GuideWork } from "../model/pull-guide"
import { GithubFeedProvider } from "./github-issues-context"
import { usePullGuide } from "./use-pull-guide"

const pull = { fullRepo: "mira/site", number: 7, base: "main" } as GithubPullItem
const saved = {
  overview: { title: "t", summary: "s", points: [], flow: { unchanged: "same" } },
  parts: [],
}
const unread = { ok: false as const, sentence: "No answer." }
const read = (current: boolean) => ({
  ok: true as const,
  guide: { guide: saved, current },
})

type Answer = typeof unread | ReturnType<typeof read>

async function opened(first: Answer) {
  let answer = first
  let work: GuideWork = "none"
  const listeners = new Set<() => void>()
  const readFilesAgain = vi.fn()
  const gateway = { readPullGuide: async () => answer } as unknown as GithubFeedGateway
  const guides = {
    subscribe: (listener: () => void) => {
      listeners.add(listener)
      return () => listeners.delete(listener)
    },
    work: () => work,
    write: () => true,
    openChat: () => undefined,
  }
  let shown: ReturnType<typeof usePullGuide> | undefined
  function Guide({ head, base }: { head: string; base: string }) {
    shown = usePullGuide({ ...pull, base }, head, [], readFilesAgain)
    return null
  }
  const root = createRoot(document.createElement("div"))
  const at = (head: string, base = "main") =>
    act(async () =>
      root.render(
        <GithubFeedProvider gateway={gateway} guides={guides}>
          <Guide head={head} base={base} />
        </GithubFeedProvider>,
      ),
    )
  await at("a")
  return {
    at,
    readFilesAgain,
    says: () => shown?.guideOffer?.message,
    shown: () => shown,
    press: () => act(async () => shown?.guideOffer?.actions?.[0]?.onPress()),
    answers: (next: Answer) => void (answer = next),
    works: (next: GuideWork) =>
      act(async () => {
        work = next
        for (const listener of listeners) listener()
      }),
  }
}

it("reads the files again for a newer guide, also when its first read failed", async () => {
  const guide = await opened(read(false))
  expect(guide.readFilesAgain).not.toHaveBeenCalled()
  await guide.works("writing")
  guide.answers(unread)
  await guide.works("ended")
  expect(guide.says()).toBe("No answer.")
  expect(guide.readFilesAgain).not.toHaveBeenCalled()
  guide.answers(read(false))
  await guide.press()
  expect(guide.readFilesAgain).toHaveBeenCalledTimes(1)
})

it("keeps a guide over newer commits as an older one, and says why it wasn't read", async () => {
  const guide = await opened(read(true))
  expect(guide.shown()?.guideStale).toBe(false)
  expect(guide.says()).toBeUndefined()
  guide.answers(unread)
  await guide.at("b")
  expect(guide.shown()?.guide).not.toBeNull()
  expect(guide.shown()?.guideStale).toBe(true)
  expect(guide.says()).toBe("No answer.")
})

it("keeps a guide as an older one when the pull request is pointed at another branch", async () => {
  const guide = await opened(read(true))
  guide.answers(read(false))
  await guide.at("a", "next")
  expect(guide.shown()?.guideStale).toBe(true)
  expect(guide.says()).toBe("This guide was written for earlier changes.")
})
