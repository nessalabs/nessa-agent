import { describe, expect, it } from "vitest"
import { ArtifactRefused } from "../../model/artifacts"
import {
  commentListingAttempts,
  readAllComments,
  type RepliesPage,
  type ThreadsPage,
} from "./artifact-comment-pages"

interface Reply {
  readonly replyId: string
}
interface Thread {
  readonly commentId: string
  readonly replies: readonly Reply[]
  readonly earlier?: string
}

function scripted(
  threads: readonly ThreadsPage<Thread>[],
  replies: readonly RepliesPage<Reply>[] = [],
) {
  const calls: string[] = []
  let thread = 0
  let reply = 0
  return {
    calls,
    read: {
      threads: async (cursor: string | undefined) => {
        calls.push(`threads ${cursor ?? "first"}`)
        const page = threads[thread++]
        if (!page) throw new Error("no page")
        return page
      },
      replies: async (commentId: string, before: string) => {
        calls.push(`replies ${commentId} ${before}`)
        const page = replies[reply++]
        if (!page) throw new Error("no page")
        return page
      },
    },
  }
}

describe("reading every comment page", () => {
  it("follows next pages and earlier replies at one change number", async () => {
    const { read, calls } = scripted(
      [
        { items: [{ commentId: "t1", replies: [] }], next: "c1", revision: 5 },
        {
          items: [{ commentId: "t2", replies: [{ replyId: "r3" }], earlier: "e1" }],
          revision: 5,
        },
      ],
      [{ items: [{ replyId: "r1" }, { replyId: "r2" }], revision: 5 }],
    )
    const listed = await readAllComments(read)
    expect(listed.change).toBe(5)
    expect(listed.comments.map((thread) => thread.commentId)).toEqual(["t1", "t2"])
    expect(listed.comments[1]?.replies.map((reply) => reply.replyId)).toEqual([
      "r1",
      "r2",
      "r3",
    ])
    expect(calls).toEqual(["threads first", "threads c1", "replies t2 e1"])
  })

  it("starts again from the first page when a later page carries another change", async () => {
    const { read, calls } = scripted([
      { items: [{ commentId: "t1", replies: [] }], next: "c1", revision: 5 },
      { items: [{ commentId: "t2", replies: [] }], revision: 6 },
      {
        items: [
          { commentId: "t1", replies: [] },
          { commentId: "t2", replies: [] },
        ],
        revision: 6,
      },
    ])
    const listed = await readAllComments(read)
    expect(listed.change).toBe(6)
    expect(listed.comments).toHaveLength(2)
    expect(calls).toEqual(["threads first", "threads c1", "threads first"])
  })

  it("starts again when a replies page carries another change", async () => {
    const { read } = scripted(
      [
        { items: [{ commentId: "t1", replies: [], earlier: "e" }], revision: 2 },
        { items: [{ commentId: "t1", replies: [{ replyId: "r9" }] }], revision: 3 },
      ],
      [{ items: [{ replyId: "r1" }], revision: 3 }],
    )
    const listed = await readAllComments(read)
    expect(listed.change).toBe(3)
    expect(listed.comments[0]?.replies.map((reply) => reply.replyId)).toEqual(["r9"])
  })

  it("gives up as unavailable when every attempt sees the threads move", async () => {
    const moving: ThreadsPage<Thread>[] = []
    for (let attempt = 0; attempt < commentListingAttempts; attempt += 1)
      moving.push(
        { items: [], next: "c", revision: attempt * 2 },
        { items: [], revision: attempt * 2 + 1 },
      )
    const { read } = scripted(moving)
    await expect(readAllComments(read)).rejects.toBeInstanceOf(ArtifactRefused)
  })
})
