import type { IssueGithubRefresh, IssuesGetGithubResult } from "@nessa/client/internal"
import { Refusal } from "@nessa/client/internal"
import { describe, expect, it } from "vitest"
import {
  closedSheet,
  pollAfterLimitMs,
  pollMs,
  stepGithubSheet,
  type GithubSheet,
} from "../../model/github-sheet"
import type { IssuesGateway } from "../ports"
import { githubSheetReader } from "./read-github"

const refused = (code: string) =>
  new Refusal("issues.getGithub", code, "no", { message: code, listed: true })

const target = { project: "gw:default", issueId: "iss_1" }

function answer(readAt: number): IssuesGetGithubResult {
  return {
    issueId: "iss_1",
    readAtMs: readAt,
    fresh: true,
    pullRequests: [],
    issues: [],
    truncated: false,
  }
}

function harness() {
  let sheet: GithubSheet = closedSheet
  const asks: {
    refresh: IssueGithubRefresh
    resolve: (read: IssuesGetGithubResult) => void
    reject: (error: unknown) => void
  }[] = []
  const waits: { ms: number; run: () => void; cancelled: boolean }[] = []
  const gateway = {
    readGithub: (_issue: string, refresh: IssueGithubRefresh) =>
      new Promise<IssuesGetGithubResult>((resolve, reject) =>
        asks.push({ refresh, resolve, reject }),
      ),
  } as unknown as IssuesGateway
  const reader = githubSheetReader({
    gateway: (project) => (project === "gw:default" ? gateway : undefined),
    timers: {
      after(ms, run) {
        const wait = { ms, run, cancelled: false }
        waits.push(wait)
        return () => {
          wait.cancelled = true
        }
      },
      now: () => 0,
    },
    sheet: () => sheet,
    step: (event) => {
      sheet = stepGithubSheet(sheet, event)
    },
  })
  const settle = () => new Promise((done) => setTimeout(done, 0))
  return {
    reader,
    asks,
    settle,
    sheet: () => sheet,
    live: () => waits.filter((wait) => !wait.cancelled),
  }
}

describe("reading an issue's GitHub work", () => {
  it("asks once on open, shows the answer, then waits to poll", async () => {
    const h = harness()
    h.reader.open(target)
    h.reader.open(target)
    expect(h.asks.map((ask) => ask.refresh)).toEqual(["cached"])
    h.asks[0]?.resolve(answer(5))
    await h.settle()
    expect(h.sheet().phase).toBe("fresh")
    expect(h.live().map((wait) => wait.ms)).toEqual([pollMs])
    h.live()[0]?.run()
    expect(h.asks).toHaveLength(2)
  })

  it("asks again once a change lands while an ask is out", async () => {
    const h = harness()
    h.reader.open(target)
    h.reader.changed(target)
    h.reader.changed(target)
    expect(h.asks).toHaveLength(1)
    h.asks[0]?.resolve(answer(5))
    await h.settle()
    expect(h.asks).toHaveLength(2)
    h.asks[1]?.resolve(answer(6))
    await h.settle()
    expect(h.sheet().read?.readAtMs).toBe(6)
    expect(h.asks).toHaveLength(2)
  })

  it("keeps a refusal's code and stops polling when closed", async () => {
    const h = harness()
    h.reader.open(target)
    h.asks[0]?.reject(refused("issue_source_not_connected"))
    await h.settle()
    expect(h.sheet()).toMatchObject({
      phase: "refused",
      refusal: "issue_source_not_connected",
    })
    h.reader.close()
    expect(h.live()).toHaveLength(0)
    expect(h.sheet().target).toBeNull()
  })

  it("asks again once GitHub's pause is over when nothing was held", async () => {
    const h = harness()
    h.reader.open(target)
    h.asks[0]?.reject(refused("issue_source_rate_limited"))
    await h.settle()
    expect(h.sheet().phase).toBe("rateLimited")
    expect(h.live().map((wait) => wait.ms)).toEqual([pollAfterLimitMs])
  })

  it("asks GitHub now when the person tries again, and drops the older answer", async () => {
    const h = harness()
    h.reader.open(target)
    h.reader.refresh()
    expect(h.asks.map((ask) => ask.refresh)).toEqual(["cached", "now"])
    h.asks[1]?.resolve(answer(9))
    h.asks[0]?.resolve(answer(3))
    await h.settle()
    expect(h.sheet().read?.readAtMs).toBe(9)
  })
})
