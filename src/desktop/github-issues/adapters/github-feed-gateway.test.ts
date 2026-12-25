import { answeringClient, refusing, type Answers } from "@nessa/client/testing"
import type {
  ClientGroups,
  GithubFeedIssue,
  GithubGetFeedResult,
} from "@nessa/client/internal"
import { describe, expect, it } from "vitest"
import { githubFeedGateway } from "./github-feed-gateway"

const agent = "nessalabs/nessa-agent"
const pages = "nessalabs/nessa-pages"

function issue(number: number, repository = agent): GithubFeedIssue {
  return {
    number,
    repository,
    title: `Issue ${number}`,
    state: "open",
    labels: [],
    author: "maya",
    comments: 0,
    createdAtMs: number,
    updatedAtMs: number,
    url: `https://github.com/${repository}/issues/${number}`,
  }
}

const pull: GithubGetFeedResult["pullRequests"][number] = {
  number: 90,
  repository: agent,
  title: "Fix 2",
  state: "open",
  review: "required",
  reviewers: [],
  checks: "pass",
  checkRuns: [],
  author: "maya",
  branch: "fix",
  base: "main",
  additions: 1,
  deletions: 1,
  linkedIssue: 2,
  hasConflicts: false,
  comments: 0,
  labels: [],
  createdAtMs: 1,
  updatedAtMs: 1,
  url: `https://github.com/${agent}/pull/90`,
}

const feed: GithubGetFeedResult = {
  viewerLogin: "maya",
  repositories: [agent, pages],
  issues: [issue(1), issue(7, pages)],
  pullRequests: [pull, { ...pull, number: 40, state: "closed" }],
  moreIssuesIn: [agent, pages],
  morePullRequestsIn: [],
  truncated: true,
  fetchedAtMs: 5,
}

function over(answers: Answers) {
  const { calls, asked } = answeringClient(answers)
  const gateway = githubFeedGateway({
    connected: async () => calls as Pick<ClientGroups, "issues">,
  })
  return { gateway, asked }
}

describe("githubFeedGateway", () => {
  it("reads every open issue of a repository the feed cut, and joins its pull request", async () => {
    const { gateway } = over({
      "github.getFeed": () => feed,
      "github.listIssues": (params: { repository: string; after?: number }) => {
        if (params.repository === pages) throw refusing("github_unreachable")
        return params.after === undefined
          ? { items: [issue(1), issue(2)], next: 50 }
          : { items: [issue(3)] }
      },
    })
    const outcome = await gateway.read()
    if (!outcome.ok) throw new Error(outcome.sentence)
    const { issues, moreIssuesIn } = outcome.data
    expect(issues.map((each) => each.key).sort()).toEqual([
      `${agent}#1`,
      `${agent}#2`,
      `${agent}#3`,
      `${pages}#7`,
    ])
    expect(issues.find((each) => each.number === 2)?.linkedPr).toBe(`${agent}#90`)
    expect(moreIssuesIn).toEqual([pages])
    expect(gateway.peek?.()).toEqual(outcome.data)
  })

  it.each([
    ["vault_locked", "vaultLocked"],
    ["github_not_connected", "notConnected"],
  ] as const)("keeps nothing when %s ends the listing", async (refusal, kind) => {
    let ended = false
    const { gateway } = over({
      "github.getFeed": () => ({ ...feed, moreIssuesIn: [agent] }),
      "github.listIssues": () => {
        if (ended) throw refusing(refusal)
        return { items: [] }
      },
    })
    expect((await gateway.read()).ok).toBe(true)
    ended = true
    expect(await gateway.read()).toMatchObject({ ok: false, kind })
    expect(gateway.peek?.()).toBeUndefined()
  })

  it("keeps a description it read, and forgets it when the vault locks", async () => {
    let locked = false
    const { gateway } = over({
      "github.getDescription": () => {
        if (locked) throw refusing("vault_locked")
        return { body: "All of it", truncated: false }
      },
    })
    expect(gateway.peekDescription?.(agent, 1)).toBeUndefined()
    await gateway.readDescription?.(agent, 1)
    expect(gateway.peekDescription?.(agent, 1)?.body).toBe("All of it")
    locked = true
    const refused = await gateway.readDescription?.(agent, 1)
    expect(refused).toEqual({
      ok: false,
      sentence: "Unlock Nessa to read your GitHub issues and pull requests.",
    })
    expect(gateway.peekDescription?.(agent, 1)).toBeUndefined()
  })
})
