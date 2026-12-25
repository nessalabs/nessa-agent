import { useState, useMemo, useEffect, useRef, useCallback } from "react"
import {
  NessaRpcError,
  type ProviderBoard,
  type ProviderBoardCard,
  type ProviderIssueDiscussion,
} from "@nessa/client"
import type { ReplyMarkdownComponents } from "@nessa-ui/react/reply-markdown"
import { AgentMarkdown } from "../../../conversation"
import { ChangeReview } from "../../ui/change-review"
import type { ChangeReviewMode } from "@nessa-ui/react/change-review"
import { CodeBlock } from "@nessa-ui/react/code-block"
import { providerFields } from "../model/issue-list"
import { providerChanges } from "../model/provider-patch"
import { Button } from "@nessa-ui/react/button"
import { DesktopIcon } from "../../ui/icons/icon-provider"
import { ChoiceMenu } from "../../ui/choice-menu"
import { Dialog } from "@nessa-ui/react/dialog"
import { statusLabels } from "../model/board"
import type { SourceSeen } from "../model/issue-source"
import { useIssues } from "./issues-context"
import { IssueComment } from "./issue-texts"

interface Reading {
  source: SourceSeen
  project: string
  feed: number
  pending: boolean
  failed?: "board" | "reviews"
  selected?: string
  board?: ProviderBoard
}

export type Talk =
  | { state: "loading"; hidden?: boolean }
  | { state: "shown"; board: ProviderBoard; discussion: ProviderIssueDiscussion }
  | { state: "unavailable" }
  | { state: "revoked" }

interface Discussion {
  source: SourceSeen
  project: string
  feed: number
  issue: string
  request: number
  talk: Talk
}

function sameSource(a: SourceSeen, b: SourceSeen) {
  return a.kind === b.kind && a.version === b.version
}

export function useProviderCards(
  project: string,
  feed: number,
  source: SourceSeen | undefined,
) {
  const issues = useIssues()
  const current = useRef(0)
  const [reading, setReading] = useState<Reading>()
  const read = useCallback(
    (poll: boolean, reviewsFor?: string) => {
      if (!source) return
      const load = issues.gateway(project)?.providerBoard
      if (!load) return
      const request = ++current.current
      const key = { source, project, feed }
      const kept = (prev?: Reading) =>
        !poll &&
        prev?.board &&
        prev.selected &&
        prev.project === project &&
        prev.feed === feed &&
        sameSource(prev.source, source)
          ? {
              selected: prev.selected,
              board: {
                ...prev.board,
                issues: prev.board.issues.map(({ reviews: _reviews, ...card }) => card),
              },
            }
          : undefined
      setReading((prev) => ({
        ...key,
        pending: true,
        ...kept(prev),
      }))
      load(
        project,
        source.version,
        poll,
        reviewsFor ? { reviews: reviewsFor } : undefined,
      ).then(
        (board) => {
          if (current.current === request)
            setReading((prev) => {
              const selected = reviewsFor ?? kept(prev)?.selected
              return {
                ...key,
                pending: false,
                ...(board ? { board } : {}),
                ...(selected ? { selected } : {}),
              }
            })
        },
        () => {
          if (current.current === request)
            setReading({
              ...key,
              pending: false,
              failed: reviewsFor ? "reviews" : "board",
            })
        },
      )
    },
    [source, project, feed, issues],
  )
  useEffect(() => {
    setReading((prev) =>
      prev &&
      source &&
      prev.project === project &&
      prev.feed === feed &&
      sameSource(prev.source, source)
        ? prev
        : undefined,
    )
    const requests = current
    const start = requests.current
    if (source)
      void Promise.resolve().then(() => {
        if (requests.current === start) read(false)
      })
    return () => {
      requests.current++
    }
  }, [read, source, project, feed])
  const active =
    reading &&
    source &&
    sameSource(reading.source, source) &&
    reading.project === project &&
    reading.feed === feed
      ? reading
      : undefined
  const detail = active?.board?.issues.find((card) => card.issueId === active.selected)
  useEffect(() => {
    if (!active?.board || !detail?.reviews) return
    const withdraw = () =>
      setReading((prev) =>
        prev === active
          ? { project, source: active.source, feed, pending: false, failed: "reviews" }
          : prev,
      )
    const watched = current.current
    const stop = issues.watchReview(
      project,
      active.board,
      { reviews: detail.issueId },
      () => {
        if (current.current !== watched) return
        withdraw()
        if (!document.hidden) read(false)
      },
    )
    function hidden() {
      if (document.hidden) {
        stop()
        withdraw()
      }
    }
    document.addEventListener("visibilitychange", hidden)
    hidden()
    return () => {
      stop()
      document.removeEventListener("visibilitychange", hidden)
    }
  }, [active, detail, project, feed, issues, read])
  const asked = useRef(0)
  const [talking, setTalking] = useState<Discussion>()
  const discuss = useCallback(
    (issue: string, poll = false) => {
      const request = ++asked.current
      if (!source) return setTalking(undefined)
      const load = issues.gateway(project)?.providerBoard
      const key = { source, project, feed, issue, request }
      if (!load) return setTalking({ ...key, talk: { state: "unavailable" } })
      if (document.hidden)
        return setTalking({ ...key, talk: { state: "loading", hidden: true } })
      setTalking({ ...key, talk: { state: "loading" } })
      load(project, source.version, poll, { discussion: issue }).then(
        (board) => {
          const discussion = board?.issues.find(
            (card) => card.issueId === issue,
          )?.discussion
          if (asked.current === request)
            setTalking({
              ...key,
              talk:
                board && discussion
                  ? { state: "shown", board, discussion }
                  : { state: "unavailable" },
            })
        },
        (failure: unknown) => {
          if (asked.current === request)
            setTalking({
              ...key,
              talk: {
                state:
                  failure instanceof NessaRpcError && failure.code === "forbidden"
                    ? "revoked"
                    : "unavailable",
              },
            })
        },
      )
    },
    [source, project, feed, issues],
  )
  const talk =
    talking &&
    source &&
    sameSource(talking.source, source) &&
    talking.project === project &&
    talking.feed === feed &&
    talking.issue === active?.selected
      ? talking
      : undefined
  useEffect(() => {
    if (!talk) return
    const { issue, request } = talk
    const { state } = talk.talk
    if (state !== "loading" && state !== "shown") return
    const waiting = state === "loading" && talk.talk.hidden === true
    const stop =
      state === "shown"
        ? issues.watchReview(project, talk.talk.board, { discussion: issue }, () => {
            if (asked.current === request) discuss(issue, true)
          })
        : () => undefined
    function visibility() {
      if (asked.current !== request || document.hidden === waiting) return
      stop()
      discuss(issue)
    }
    document.addEventListener("visibilitychange", visibility)
    visibility()
    return () => {
      stop()
      document.removeEventListener("visibilitychange", visibility)
    }
  }, [talk, project, issues, discuss])
  return {
    board: active?.board,
    detail,
    reviews: (issue: string) => {
      asked.current++
      setTalking(undefined)
      read(false, issue)
    },
    discussion: talk?.talk,
    discuss: () => {
      if (active?.selected) discuss(active.selected, true)
    },
    inspect: (selected: string) => {
      if (selected && active?.board) discuss(selected)
      else {
        asked.current++
        setTalking(undefined)
      }
      setReading((prev) => {
        if (!prev?.board || prev !== active) return prev
        const issues = prev.board.issues.map(({ reviews: _reviews, ...card }) => card)
        return { ...prev, selected, board: { ...prev.board, issues } }
      })
    },
    pending: active?.pending,
    failed: active?.failed,
    sync: () => read(true),
    reload: () => read(false),
  }
}

export function ProviderMeta({ card }: { card: ProviderBoardCard }) {
  const fields = providerFields(card)
  return fields.length ? (
    <span className="issue-provider-meta">{fields.join(" · ")}</span>
  ) : null
}

export function ProviderDetail({
  card,
  close,
  reviews,
  discussion,
  retry,
}: {
  card: ProviderBoardCard
  close: () => void
  reviews: (issue: string) => void
  discussion?: Talk
  retry: () => void
}) {
  if (card.reviews?.length) return <LinkedReviews items={card.reviews} close={close} />
  const state = statusLabels[card.status]
  const info = [...new Set([state, ...providerFields(card)])]
  return (
    <Dialog
      open
      title={<bdi className="issue-provider-title">{card.title.trim() || "Task"}</bdi>}
      size="lg"
      onOpenChange={(open) => {
        if (!open) close()
      }}
    >
      <div className="issue-provider-detail">
        <div className="issue-provider-info">
          <span>Read-only</span>
          <div>{info.join(" · ")}</div>
          <Button variant="secondary" size="28" onClick={() => reviews(card.issueId)}>
            <DesktopIcon name="branch" size={15} />
            View reviews
          </Button>
        </div>
        <IssueDiscussion talk={discussion} retry={retry} />
      </div>
    </Dialog>
  )
}

type Review = NonNullable<ProviderBoardCard["reviews"]>[number]

const prose: ReplyMarkdownComponents = {
  a: ({ children }) => <span>{children}</span>,
  img: ({ alt }) => <span>{typeof alt === "string" ? alt : null}</span>,
}

function fence({ code }: { code: string }) {
  return (
    <pre>
      <code>{code}</code>
    </pre>
  )
}

function Prose({ children }: { children: string }) {
  return (
    <AgentMarkdown components={prose} renderFence={fence} dir="auto">
      {children}
    </AgentMarkdown>
  )
}

function IssueDiscussion({ talk, retry }: { talk?: Talk; retry: () => void }) {
  if (!talk || talk.state === "loading")
    return (
      <section className="issue-provider-discussion" aria-busy="true">
        <p className="issue-detail-quiet">Reading…</p>
      </section>
    )
  if (talk.state === "revoked")
    return (
      <section className="issue-provider-discussion">
        <p className="issue-detail-quiet">
          This discussion is no longer available to you.
        </p>
      </section>
    )
  if (talk.state === "unavailable")
    return (
      <section className="issue-provider-discussion">
        <p className="issue-detail-quiet">Discussion unavailable.</p>
        <div>
          <Button variant="secondary" size="28" onClick={retry}>
            Try again
          </Button>
        </div>
      </section>
    )
  const { body, comments } = talk.discussion
  return (
    <section className="issue-provider-discussion" aria-label="Discussion">
      {body.trim() ? (
        <div className="issue-comment-text">
          <Prose>{body}</Prose>
        </div>
      ) : null}
      <section className="issue-activity" aria-label="Comments">
        <header className="issue-activity-head">
          <h3>
            Comments
            <span className="issues-count nessa-count">{comments.length}</span>
          </h3>
        </header>
        <div className="issue-timeline">
          {comments.map((comment, i) => (
            <IssueComment key={i} seed={comment.author} name={comment.author}>
              <Prose>{comment.body}</Prose>
            </IssueComment>
          ))}
        </div>
      </section>
    </section>
  )
}

function LinkedReviews({ items, close }: { items: Review[]; close: () => void }) {
  const [selected, select] = useState("0")
  const [revision, setRevision] = useState<string>()
  const review = items[Number(selected)]
  if (!review) return null
  const revisions = review.revisions ?? []
  const index = revision ?? String(Math.max(0, revisions.length - 1))
  return (
    <Revision
      key={JSON.stringify([selected, review.snapshotId, index])}
      review={review}
      revision={Number(index)}
      close={close}
    >
      <div className="issue-provider-context">
        {items.length === 1 ? (
          <bdi>{review.title}</bdi>
        ) : (
          <ChoiceMenu
            label="Review"
            value={selected}
            options={items.map((item, i) => ({ id: String(i), label: item.title }))}
            onChange={(id) => {
              select(id)
              setRevision(undefined)
            }}
          />
        )}
        <span>
          {review.lifecycle === "unavailable" ? "Status unavailable" : review.lifecycle}
        </span>
        {revisions.length <= 1 && (
          <span>
            {review.revisionCount} {review.revisionCount === 1 ? "revision" : "revisions"}
          </span>
        )}
        {revisions.length > 1 && (
          <ChoiceMenu
            label="Revision"
            value={index}
            options={revisions.map((_, i) => ({
              id: String(i),
              label: "Revision " + (i + 1) + " of " + review.revisionCount,
            }))}
            onChange={setRevision}
          />
        )}
      </div>
    </Revision>
  )
}

function Revision({
  review,
  revision,
  close,
  children,
}: {
  review: Review
  revision: number
  close: () => void
  children: React.ReactNode
}) {
  const [hidden, setHidden] = useState(() => window.innerWidth < 960)
  const [mode, setMode] = useState<ChangeReviewMode>("diff")
  const [layout, setLayout] = useState<"unified" | "split">("unified")
  const [reviewed, mark] = useState(new Set<string>())
  const source = review.revisions?.[revision]?.files
  const { files, texts, totals, entries } = useMemo(
    () =>
      providerChanges(
        source ?? [],
        review.revisions?.flatMap((item) => item.files),
      ),
    [source, review.revisions],
  )
  const notes = entries.filter(({ file, diff }) => !diff || file.discussions.length)
  return (
    <ChangeReview
      frame={{
        onClose: close,
        sidebarHidden: hidden,
        onSidebarHiddenChange: setHidden,
        hideEmptyControls: true,
      }}
      repository={{ name: review.title, branch: null, baseRef: null }}
      files={files}
      texts={texts}
      totals={totals}
      guide={null}
      guideStale={false}
      truncated={files.length !== entries.length}
      onNeedTexts={() => {}}
      reviewed={reviewed}
      onReviewedChange={(path, on) =>
        mark((prev) => {
          const next = new Set(prev)
          if (on) next.add(path)
          else next.delete(path)
          return next
        })
      }
      mode={mode}
      onModeChange={setMode}
      layout={layout}
      onLayoutChange={setLayout}
    >
      {(main) => (
        <div className="issue-provider-review">
          {children}
          <div className="issue-provider-content">
            {files.length ? main : null}
            {!entries.length && <p>{source ? "No files" : "Files unavailable"}</p>}
            {notes.length > 0 && (
              <aside aria-label="Review details">
                {files.length > 0 && files.length < entries.length && (
                  <p>
                    Progress covers {files.length} of {entries.length} files.
                  </p>
                )}
                {notes.map(({ file, path, diff }) => (
                  <section key={path}>
                    <bdi>{path}</bdi>
                    {!diff &&
                      (file.patch ? (
                        <CodeBlock language="diff" code={file.patch} />
                      ) : (
                        <p>
                          {file.patch === undefined
                            ? "Checkout required for diff"
                            : "Empty patch"}
                        </p>
                      ))}
                    {file.discussions.map((thread, i) => (
                      <div className="issue-provider-thread" key={i}>
                        <span>
                          {thread.side === "before" ? "Before" : "After"} · Line{" "}
                          {thread.line} · {thread.resolved ? "Resolved" : "Open"}
                        </span>
                        {thread.comments.map((comment, j) => (
                          <AgentMarkdown
                            components={prose}
                            renderFence={fence}
                            dir="auto"
                            key={j}
                          >
                            {comment}
                          </AgentMarkdown>
                        ))}
                      </div>
                    ))}
                  </section>
                ))}
              </aside>
            )}
          </div>
        </div>
      )}
    </ChangeReview>
  )
}
