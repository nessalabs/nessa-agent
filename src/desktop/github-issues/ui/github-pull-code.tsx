import { useCallback, useEffect, useMemo, useState } from "react"
import { Button } from "@nessa-ui/react/button"
import type { ChangeReviewMode } from "@nessa-ui/react/change-review"
import type { DiffFileText } from "@nessa-ui/react/diff-file"
import { EmptyState } from "@nessa-ui/react/empty-state"
import { StatusLabel } from "@nessa-ui/react/status-label"
import { useReviewMarks } from "../../adapters/review-marks-storage"
import { ChangeReview, useReviewSidebar } from "../../ui/change-review"
import { reviewMark } from "../../workspace/model/changes"
import type { GithubPullItem } from "../model/github-issues-model"
import {
  changedFile,
  pullFileText,
  pullTotals,
  type PullFile,
  type PullFiles,
} from "../model/pull-changes"
import { GithubDescriptionText } from "./github-description"
import { useGithubFeedGateway } from "./use-github-feed-gateway"

function oncePerFile() {
  const texts = new WeakMap<PullFile, DiffFileText>()
  return (file: PullFile) => {
    const text = texts.get(file) ?? pullFileText(file)
    texts.set(file, text)
    return text
  }
}

interface Reading {
  readonly read: PullFiles | null
  readonly busy: boolean
  readonly failure: string | null
}

function usePullFiles(pull: GithubPullItem) {
  const gateway = useGithubFeedGateway()
  const { fullRepo, number } = pull
  const [attempt, setAttempt] = useState(0)
  const [state, setState] = useState<Reading>(() => ({
    read: gateway?.peekPullFiles?.(fullRepo, number) ?? null,
    busy: true,
    failure: null,
  }))
  useEffect(() => {
    let left = false
    const held = gateway?.peekPullFiles?.(fullRepo, number) !== undefined
    void gateway
      ?.readPullFiles?.(fullRepo, number, {
        wanted: () => !left,
        onPart: (read) => {
          if (!left && !held) setState({ read, busy: true, failure: null })
        },
      })
      .then((outcome) => {
        if (left) return
        setState((shown) =>
          outcome.ok
            ? { read: outcome.read, busy: false, failure: null }
            : { read: shown.read, busy: false, failure: outcome.sentence },
        )
      })
    return () => {
      left = true
    }
  }, [gateway, fullRepo, number, attempt])
  const retry = useCallback(() => {
    setState((shown) => ({ ...shown, busy: true, failure: null }))
    setAttempt((count) => count + 1)
  }, [])
  return { ...state, retry }
}

function NoCode({
  read,
  busy,
  failure,
  retry,
}: Reading & { readonly retry: () => void }) {
  const state = failure ? "failed" : busy ? "loading" : "empty"
  return (
    <div data-pull-code={state} className="h-full px-5">
      {failure || (!busy && read?.complete === false) ? (
        <EmptyState
          title="The code could not be read"
          description={failure ?? "GitHub listed no files for this pull request."}
          action={
            <Button variant="tinted" size="sm" onClick={retry}>
              Try again
            </Button>
          }
        />
      ) : busy ? null : (
        <EmptyState
          title="No changes to show"
          description="This pull request changes no files."
        />
      )}
    </div>
  )
}

export function GithubPullCode({
  pull,
  onClose,
}: {
  pull: GithubPullItem
  onClose: () => void
}) {
  const { read, busy, failure, retry } = usePullFiles(pull)
  const [mode, setMode] = useState<ChangeReviewMode>("diff")
  const [layout, setLayout] = useState<"unified" | "split">("unified")
  const [sidebarHidden, setSidebarHidden] = useReviewSidebar()
  const [wanted, setWanted] = useState<ReadonlySet<string>>(() => new Set())
  const [marks, mark] = useReviewMarks()
  const title = `#${pull.number} ${pull.title}`
  const root = `${pull.fullRepo.toLowerCase()}#${pull.number}`

  const files = useMemo(() => (read?.files ?? []).map(changedFile), [read])
  const totals = useMemo(
    () => (read ? pullTotals(read) : { files: 0, additions: 0, deletions: 0 }),
    [read],
  )
  const [textOf] = useState(oncePerFile)
  const texts = useMemo(() => {
    const shown = new Map<string, DiffFileText>()
    for (const file of read?.files ?? [])
      if (wanted.has(file.path)) shown.set(file.path, textOf(file))
    return shown
  }, [read, wanted, textOf])
  const need = useCallback(
    (paths: readonly string[]) => setWanted((held) => new Set([...held, ...paths])),
    [],
  )
  const marked = useMemo(
    () => new Map(files.map((file) => [file.path, reviewMark("github", root, file)])),
    [files, root],
  )
  const reviewed = useMemo(
    () => new Set([...marked].filter(([, id]) => marks.has(id)).map(([path]) => path)),
    [marked, marks],
  )

  return (
    <ChangeReview
      frame={{
        title,
        onClose,
        sidebarHidden,
        onSidebarHiddenChange: setSidebarHidden,
        hideEmptyControls: true,
        ...(busy && {
          loading: (
            <p role="status" className="ps-2 text-muted-foreground nessa-text-3">
              Loading the code…
            </p>
          ),
        }),
      }}
      repository={{ name: pull.fullRepo, branch: pull.branch, baseRef: pull.base }}
      totals={totals}
      files={files}
      guide={null}
      guideStale={false}
      guideOffer={{
        message:
          "Nobody has written a guide for this pull request. Diff shows every file.",
      }}
      intro={{
        title: pull.title,
        body: (
          <div className="gh-said">
            <GithubDescriptionText item={pull} />
          </div>
        ),
      }}
      joinFolders
      truncated={!busy && read?.complete === false}
      texts={texts}
      onNeedTexts={need}
      reviewed={reviewed}
      onReviewedChange={(path, on) => {
        const id = marked.get(path)
        if (id) mark(id, on)
      }}
      mode={mode}
      onModeChange={setMode}
      layout={layout}
      onLayoutChange={setLayout}
    >
      {(main) =>
        files.length === 0 ? (
          <NoCode read={read} busy={busy} failure={failure} retry={retry} />
        ) : (
          <div className="flex h-full min-h-0 flex-col">
            {failure ? (
              <div
                data-pull-code-failure=""
                className="flex shrink-0 items-center gap-3 px-5 py-2"
              >
                <StatusLabel tone="bad">{failure}</StatusLabel>
                <Button variant="tinted" size="sm" onClick={retry}>
                  Try again
                </Button>
              </div>
            ) : busy && read?.complete === false ? (
              <p
                role="status"
                data-pull-code-more=""
                className="shrink-0 px-5 pb-2 text-muted-foreground nessa-text-2"
              >
                Loading more files…
              </p>
            ) : null}
            <div className="min-h-0 flex-1">{main}</div>
          </div>
        )
      }
    </ChangeReview>
  )
}
