import { answeringClient, refusing, type Answers } from "@nessa/client/testing"
import type {
  ClientGroups,
  GithubFeedIssue,
  GithubGetFeedResult,
  GithubGetPullResult,
  GithubPullFile,
} from "@nessa/client/internal"
import { describe, expect, it } from "vitest"
import { findPull, githubFeedGateway } from "./github-feed-gateway"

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
    connected: async () => calls as Pick<ClientGroups, "issues" | "sessions">,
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

const changed = (path: string, over: Partial<GithubPullFile> = {}): GithubPullFile => ({
  path,
  status: "modified",
  additions: 1,
  deletions: 0,
  patch: "@@ -1 +1,2 @@\n a\n+b",
  patchTruncated: false,
  ...over,
})

const commit = (digit: number) => String(digit).repeat(40)

const follow = (wanted = () => true) => {
  const parts: number[] = []
  return {
    parts,
    follower: {
      wanted,
      onPart: (read: { files: readonly unknown[] }) => void parts.push(read.files.length),
    },
  }
}

const told = (head: string, lines = 1): GithubGetPullResult => ({
  pull: { ...pull, additions: lines, deletions: 0 },
  checksComplete: true,
  head,
  body: "",
  bodyTruncated: false,
  reviews: [],
  reviewsTruncated: false,
  notesComplete: true,
  mergeable: "ready",
  methods: [],
})

describe("a pull request's files", () => {
  it("joins every part, tells each, and keeps the whole", async () => {
    const { gateway, asked } = over({
      "github.getPull": () => told(commit(1), 2),
      "github.listPullFiles": ({ after }: { after?: number }) =>
        after === undefined
          ? { items: [changed("a")], head: commit(1), next: 7 }
          : { items: [changed("b")], head: commit(1) },
    })
    const { parts, follower } = follow()
    const outcome = await gateway.readPullFiles?.(agent, 90, follower)
    if (!outcome?.ok) throw new Error("refused")
    expect(outcome.read.files.map((file) => file.path)).toEqual(["a", "b"])
    expect(outcome.read.complete).toBe(true)
    expect(parts).toEqual([1])
    expect(asked).toHaveLength(4)
    expect(gateway.peekPullFiles?.(agent.toUpperCase(), 90)).toBe(outcome.read)
  })

  it("reads again from the first file when a commit lands between two parts", async () => {
    let head = commit(1)
    const { gateway } = over({
      "github.getPull": () => told(head, 2),
      "github.listPullFiles": ({ after }: { after?: number }) => {
        const at = { items: [changed(`${after ?? "first"}-${head[0]}`)], head }
        if (after !== undefined) return at
        head = commit(2)
        return { ...at, next: 1 }
      },
    })
    const outcome = await gateway.readPullFiles?.(agent, 90, follow().follower)
    if (!outcome?.ok) throw new Error("refused")
    expect(outcome.read.files.map((file) => file.path)).toEqual(["first-2", "1-2"])
  })

  it("reads again when the base branch changes between two parts, and tells the new one", async () => {
    let base = "main"
    const { gateway } = over({
      "github.getPull": () => {
        const now = told(commit(1), 2)
        return { ...now, pull: { ...now.pull, base } }
      },
      "github.listPullFiles": ({ after }: { after?: number }) => {
        const at = { items: [changed(`${after ?? "first"}-${base}`)], head: commit(1) }
        if (after !== undefined) return at
        base = "next"
        return { ...at, next: 1 }
      },
    })
    const outcome = await gateway.readPullFiles?.(agent, 90, follow().follower)
    if (!outcome?.ok) throw new Error("refused")
    expect(outcome.read.base).toBe("next")
    expect(outcome.read.files.map((file) => file.path)).toEqual(["first-next", "1-next"])
  })

  it("gives up on a pull request that never holds still", async () => {
    let head = 0
    const { gateway } = over({
      "github.getPull": () => told(commit(9)),
      "github.listPullFiles": () => ({
        items: [changed("a")],
        head: commit((head += 1)),
        next: 1,
      }),
    })
    expect(await gateway.readPullFiles?.(agent, 90, follow().follower)).toEqual({
      ok: false,
      sentence: "The pull request kept changing while it was read. Try again.",
    })
    expect(head).toBe(3)
    expect(gateway.peekPullFiles?.(agent, 90)).toBeUndefined()
  })

  it("asks for the commit again when a part names none, and reads again if it moved", async () => {
    const heads = [commit(1), commit(2)]
    let reads = 0
    const { gateway } = over({
      "github.getPull": () => told(heads.shift() ?? commit(2)),
      "github.listPullFiles": () => {
        reads += 1
        return { items: [changed(`read-${reads}`, { status: "deleted" })] }
      },
    })
    const outcome = await gateway.readPullFiles?.(agent, 90, follow().follower)
    if (!outcome?.ok) throw new Error("refused")
    expect(outcome.read.files.map((file) => file.path)).toEqual(["read-2"])
  })

  it("tells no part whose commit is not known yet", async () => {
    const { gateway } = over({
      "github.getPull": () => told(commit(1)),
      "github.listPullFiles": ({ after }: { after?: number }) =>
        after === undefined
          ? { items: [changed("a", { status: "deleted" })], next: 1 }
          : {
              items: [changed(`b${after}`)],
              head: commit(1),
              ...(after === 1 && { next: 2 }),
            },
    })
    const { parts, follower } = follow()
    const outcome = await gateway.readPullFiles?.(agent, 90, follower)
    if (!outcome?.ok) throw new Error("refused")
    expect(outcome.read.files.map((file) => file.path)).toEqual(["a", "b1", "b2"])
    expect(parts).toEqual([])
  })

  it("asks for the files only once it knows the commit they should be of", async () => {
    const heads = [commit(1), commit(2)]
    let known = commit(1)
    const { gateway } = over({
      "github.getPull": async () => {
        await Promise.resolve()
        known = heads.shift() ?? commit(2)
        return told(known)
      },
      "github.listPullFiles": () => ({
        items: [changed(`of-${known}`, { status: "deleted" })],
      }),
    })
    const outcome = await gateway.readPullFiles?.(agent, 90, follow().follower)
    if (!outcome?.ok) throw new Error("refused")
    expect(outcome.read.files.map((file) => file.path)).toEqual([`of-${commit(2)}`])
  })

  it("says the list is not whole when lines are missing from it", async () => {
    const { gateway } = over({
      "github.getPull": () => told(commit(1), 400),
      "github.listPullFiles": () => ({ items: [changed("a")], head: commit(1) }),
    })
    const outcome = await gateway.readPullFiles?.(agent, 90, follow().follower)
    expect(outcome).toMatchObject({ ok: true, read: { complete: false } })
  })

  it("stops asking once nobody looks, and does not keep the part it has", async () => {
    const { gateway, asked } = over({
      "github.getPull": () => told(commit(1)),
      "github.listPullFiles": () => ({ items: [changed("a")], head: commit(1), next: 1 }),
    })
    await gateway.readPullFiles?.(agent, 90, follow(() => false).follower)
    expect(asked).toHaveLength(2)
    expect(gateway.peekPullFiles?.(agent, 90)).toBeUndefined()
  })

  it("marks a file by its change, and by the commit when the change is not whole", async () => {
    let head = commit(1)
    const { gateway } = over({
      "github.getPull": () => told(head),
      "github.listPullFiles": () => ({
        items: [
          changed("whole"),
          changed("cut", { patchTruncated: true }),
          changed("large", { patch: undefined }),
        ],
        head,
      }),
    })
    const marks = async () => {
      const outcome = await gateway.readPullFiles?.(agent, 90, follow().follower)
      if (!outcome?.ok) throw new Error("refused")
      return outcome.read.files.map((file) => file.mark)
    }
    const before = await marks()
    head = commit(2)
    const after = await marks()
    expect(after.map((mark, at) => mark === before[at])).toEqual([true, false, false])
  })

  it("says why the code can't be read, and forgets it when the vault locks", async () => {
    let locked = false
    const { gateway } = over({
      "github.getPull": () => told(commit(1)),
      "github.listPullFiles": () => {
        if (locked) throw refusing("vault_locked")
        return { items: [changed("a")], head: commit(1) }
      },
    })
    await gateway.readPullFiles?.(agent, 90, follow().follower)
    expect(gateway.peekPullFiles?.(agent, 90)?.files).toHaveLength(1)
    locked = true
    expect(await gateway.readPullFiles?.(agent, 90, follow().follower)).toEqual({
      ok: false,
      sentence: "Unlock Nessa to read your GitHub issues and pull requests.",
    })
    expect(gateway.peekPullFiles?.(agent, 90)).toBeUndefined()
  })
})

describe("finding a branch’s pull request", () => {
  const asking = (answers: Answers) => {
    const { calls, asked } = answeringClient(answers)
    return { found: findPull(calls, agent, "fix"), asked }
  }

  it("[CHATCARD-005|unit|found] tells the pull request the gateway found, or none", async () => {
    const { found, asked } = asking({
      "github.findPull": () => ({
        found: { pull, checksComplete: true, mergeable: "ready" },
      }),
    })
    expect(await found).toMatchObject({
      kind: "found",
      pull: { number: 90, url: pull.url, runs: [], mergeable: "ready" },
    })
    expect(asked[0]?.params).toEqual({ repository: agent, branch: "fix" })
    expect(await asking({ "github.findPull": () => ({}) }).found).toEqual({
      kind: "none",
    })
  })

  it("[CHATCARD-006|unit|refused] tells a missing sign-in from a repository it may not read", async () => {
    const kindOf = async (code: string) =>
      (
        await asking({
          "github.findPull": async () => {
            throw refusing(code)
          },
        }).found
      ).kind
    for (const code of ["github_not_connected", "vault_locked"])
      expect(await kindOf(code)).toBe("signedOut")
    for (const code of [
      "github_not_found",
      "github_rejected",
      "invalid_request",
      "not_supported",
      "not_allowed",
    ])
      expect(await kindOf(code)).toBe("none")
    await expect(kindOf("github_unreachable")).rejects.toThrow()
  })
})
