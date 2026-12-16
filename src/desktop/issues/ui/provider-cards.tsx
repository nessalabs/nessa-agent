import { useState, useMemo, useEffect, useRef, useCallback } from "react"
import type { ProviderBoard, ProviderBoardCard } from "@nessa/client"
import {
  ReplyMarkdown,
  type ReplyMarkdownComponents,
} from "@nessa-ui/react/reply-markdown"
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

interface Reading {
  source: SourceSeen
  project: string
  feed: number
  pending: boolean
  failed?: "board" | "reviews"
  selected?: string
  board?: ProviderBoard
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
      setReading({ ...key, pending: true })
      load(project, source.version, poll, reviewsFor).then(
        (board) => {
          if (current.current === request)
            setReading({
              ...key,
              pending: false,
              ...(board ? { board } : {}),
              ...(reviewsFor ? { selected: reviewsFor } : {}),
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
    setReading(undefined)
    const requests = current
    const start = requests.current
    if (source)
      void Promise.resolve().then(() => {
        if (requests.current === start) read(false)
      })
    return () => {
      requests.current++
    }
  }, [read, source])
  const active =
    reading &&
    reading.source === source &&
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
    const stop = issues.watchReview(project, active.board, detail.issueId, () => {
      if (current.current !== watched) return
      withdraw()
      if (!document.hidden) read(false)
    })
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
  return {
    board: active?.board,
    detail,
    reviews: (issue: string) => read(false, issue),
    inspect: (selected: string) =>
      setReading((prev) => {
        if (!prev?.board || prev !== active) return prev
        const issues = prev.board.issues.map(({ reviews: _reviews, ...card }) => card)
        return { ...prev, selected, board: { ...prev.board, issues } }
      }),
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
}: {
  card: ProviderBoardCard
  close: () => void
  reviews: (issue: string) => void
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
                          <ReplyMarkdown
                            components={prose}
                            renderFence={fence}
                            dir="auto"
                            key={j}
                          >
                            {comment}
                          </ReplyMarkdown>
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
