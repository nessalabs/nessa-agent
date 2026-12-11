import { ArtifactRefused } from "../../model/artifacts"

export interface PagedThread<Reply> {
  readonly commentId: string
  readonly replies: readonly Reply[]
  readonly earlier?: string
}

export interface ThreadsPage<Thread> {
  readonly comments: readonly Thread[]
  readonly next?: string
  readonly change: number
}

export interface RepliesPage<Reply> {
  readonly replies: readonly Reply[]
  readonly earlier?: string
  readonly change: number
}

export interface CommentPageReaders<Thread, Reply> {
  threads(cursor: string | undefined): Promise<ThreadsPage<Thread>>
  replies(commentId: string, before: string): Promise<RepliesPage<Reply>>
}

export const commentListingAttempts = 4

export async function readAllComments<Reply, Thread extends PagedThread<Reply>>(
  read: CommentPageReaders<Thread, Reply>,
): Promise<{ readonly comments: readonly Thread[]; readonly change: number }> {
  for (let attempt = 0; attempt < commentListingAttempts; attempt += 1) {
    const listed = await listingAtOneChange(read)
    if (listed) return listed
  }
  throw new ArtifactRefused("unavailable")
}

async function listingAtOneChange<Reply, Thread extends PagedThread<Reply>>(
  read: CommentPageReaders<Thread, Reply>,
): Promise<
  { readonly comments: readonly Thread[]; readonly change: number } | undefined
> {
  const first = await read.threads(undefined)
  const change = first.change
  const threads: Thread[] = [...first.comments]
  let next = first.next
  while (next !== undefined) {
    const page = await read.threads(next)
    if (page.change !== change) return undefined
    threads.push(...page.comments)
    next = page.next
  }
  const whole: Thread[] = []
  for (const thread of threads) {
    let replies = thread.replies
    let before = thread.earlier
    while (before !== undefined) {
      const page = await read.replies(thread.commentId, before)
      if (page.change !== change) return undefined
      replies = [...page.replies, ...replies]
      before = page.earlier
    }
    whole.push({ ...thread, replies })
  }
  return { comments: whole, change }
}
