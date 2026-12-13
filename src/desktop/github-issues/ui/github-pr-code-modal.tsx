import { useCallback, useEffect, useMemo, useRef, useState } from "react"
import { ChangesView as ChangeReview } from "@nessa-ui/react/change-review"
import type { DiffFileText } from "@nessa-ui/react/diff-file"
import { ExternalLink, Github, LoaderCircle, X } from "lucide-react"
import type { GithubPullFile } from "@nessa/client"
import { safeHttpsUrl, type GithubPullItem } from "../model/github-issues-model"
import { useGithubFeedGateway, useGithubOpenUrl } from "./github-issues-context"

interface LoadedPullFiles {
  readonly baseSha: string
  readonly headSha: string
  readonly files: readonly GithubPullFile[]
  readonly truncated: boolean
}

function toChangedStatus(
  status: GithubPullFile["status"],
): "added" | "modified" | "deleted" | "renamed" {
  if (status === "added" || status === "deleted" || status === "renamed") return status
  return "modified"
}

export function GithubPrCodeModal({
  pull,
  onClose,
}: {
  pull: GithubPullItem
  onClose: () => void
}) {
  const gateway = useGithubFeedGateway()
  const openUrl = useGithubOpenUrl()
  const closeRef = useRef<HTMLButtonElement>(null)
  const [loaded, setLoaded] = useState<LoadedPullFiles | null>(null)
  const [loading, setLoading] = useState(true)
  const [error, setError] = useState<string | null>(null)
  const [mode, setMode] = useState<"overview" | "guide" | "diff">("diff")
  const [layout, setLayout] = useState<"unified" | "split">("unified")
  const [reviewed, setReviewed] = useState<ReadonlySet<string>>(() => new Set())
  const [texts, setTexts] = useState<ReadonlyMap<string, DiffFileText>>(() => new Map())
  const requestedRef = useRef<Set<string>>(new Set())
  const mountedRef = useRef(true)

  useEffect(() => {
    mountedRef.current = true
    closeRef.current?.focus()
    return () => {
      mountedRef.current = false
    }
  }, [])

  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        event.preventDefault()
        event.stopImmediatePropagation()
        onClose()
      }
    }
    window.addEventListener("keydown", onKey, true)
    return () => window.removeEventListener("keydown", onKey, true)
  }, [onClose])

  const fetchFiles = useCallback(() => {
    if (!gateway?.readPullFiles) {
      setLoading(false)
      setError("Pull request diff isn’t available on this gateway.")
      return
    }
    setLoading(true)
    setError(null)
    requestedRef.current.clear()
    setTexts(new Map())
    void gateway.readPullFiles(pull.fullRepo, pull.number).then((outcome) => {
      if (!mountedRef.current) return
      setLoading(false)
      if (outcome.ok) {
        setLoaded({
          baseSha: outcome.baseSha,
          headSha: outcome.headSha,
          files: outcome.files,
          truncated: outcome.truncated,
        })
      } else {
        setError(outcome.sentence)
      }
    })
  }, [gateway, pull.fullRepo, pull.number])

  useEffect(() => {
    fetchFiles()
  }, [fetchFiles])

  const filesByPath = useMemo(
    () => new Map((loaded?.files ?? []).map((file) => [file.path, file])),
    [loaded],
  )

  const changedFiles = useMemo(
    () =>
      (loaded?.files ?? []).map((file) => ({
        path: file.path,
        oldPath: file.oldPath ?? null,
        status: toChangedStatus(file.status),
        additions: file.additions,
        deletions: file.deletions,
        binary: file.binary,
        newBlob:
          file.status === "deleted" ? null : `${loaded?.headSha ?? ""}:${file.path}`,
        oldBlob:
          file.status === "added"
            ? null
            : `${loaded?.baseSha ?? ""}:${file.oldPath ?? file.path}`,
      })),
    [loaded],
  )

  const totals = useMemo(() => {
    let additions = 0
    let deletions = 0
    for (const file of loaded?.files ?? []) {
      additions += file.additions
      deletions += file.deletions
    }
    return {
      files: loaded?.files.length ?? 0,
      additions,
      deletions,
    }
  }, [loaded])

  const loadOneFile = useCallback(
    (path: string, force = false) => {
      if (!loaded || !gateway?.readPullFileText) return
      if (!force && requestedRef.current.has(path)) return
      const file = filesByPath.get(path)
      if (!file) return
      requestedRef.current.add(path)
      if (file.binary) {
        setTexts((prev) => {
          const next = new Map(prev)
          next.set(path, { state: "binary" })
          return next
        })
        return
      }
      setTexts((prev) => {
        const next = new Map(prev)
        next.set(path, { state: "loading" })
        return next
      })
      void gateway
        .readPullFileText({
          repository: pull.fullRepo,
          path: file.path,
          ...(file.oldPath ? { oldPath: file.oldPath } : {}),
          ...(file.status !== "added" ? { baseSha: loaded.baseSha } : {}),
          ...(file.status !== "deleted" ? { headSha: loaded.headSha } : {}),
        })
        .then((outcome) => {
          if (!mountedRef.current) return
          setTexts((prev) => {
            const next = new Map(prev)
            if (!outcome.ok) {
              next.set(path, {
                state: "error",
                message: outcome.sentence,
                retry: () => loadOneFile(path, true),
              })
              return next
            }
            const res = outcome.result
            if (res.state === "binary") {
              next.set(path, { state: "binary" })
            } else if (res.state === "tooLarge") {
              next.set(path, { state: "tooLarge", limit: res.limit ?? 110_000 })
            } else {
              next.set(path, {
                state: "ready",
                oldText: res.oldText ?? null,
                newText: res.newText ?? null,
              })
            }
            return next
          })
        })
    },
    [loaded, gateway, filesByPath, pull.fullRepo],
  )

  const handleNeedTexts = useCallback(
    (paths: readonly string[]) => {
      for (const path of paths) {
        loadOneFile(path, false)
      }
    },
    [loadOneFile],
  )

  const handleReviewedChange = useCallback((path: string, on: boolean) => {
    setReviewed((prev) => {
      const next = new Set(prev)
      if (on) next.add(path)
      else next.delete(path)
      return next
    })
  }, [])

  const safeFilesUrl = safeHttpsUrl(`${pull.url}/files`)

  return (
    <div
      className="gh-scrim gh-code-scrim"
      onClick={(event) => {
        if (event.target === event.currentTarget) onClose()
      }}
    >
      <div
        className="gh-modal gh-code-modal"
        role="dialog"
        aria-modal="true"
        aria-label={`Code changes for ${pull.repo} #${pull.number}`}
        data-changes-view=""
        data-changes-mode={mode}
      >
        {loaded ? (
          <ChangeReview
            repository={{
              name: pull.fullRepo,
              branch: pull.branch,
              baseRef: pull.base,
            }}
            totals={totals}
            files={changedFiles}
            guide={null}
            guideStale={false}
            truncated={loaded.truncated}
            texts={texts}
            onNeedTexts={handleNeedTexts}
            reviewed={reviewed}
            onReviewedChange={handleReviewedChange}
            mode={mode}
            onModeChange={setMode}
            layout={layout}
            onLayoutChange={setLayout}
          >
            {({ toolbar, sidebar, main }) => (
              <>
                <div className="gh-mhead gh-code-head">
                  <Github />
                  <span className="gh-code-title">
                    {pull.repo} · PR #{pull.number} · {pull.title}
                  </span>
                  <span className="sp" />
                  <div className="gh-code-toolbar">{toolbar}</div>
                  {safeFilesUrl ? (
                    <button
                      type="button"
                      className="gh-ibtn"
                      aria-label="Open files on GitHub"
                      title="Open files on GitHub"
                      onClick={() => openUrl(safeFilesUrl)}
                    >
                      <ExternalLink />
                    </button>
                  ) : null}
                  <button
                    ref={closeRef}
                    type="button"
                    className="gh-ibtn"
                    aria-label="Close code view"
                    onClick={onClose}
                  >
                    <X />
                  </button>
                </div>
                <div className="gh-code-body">
                  {sidebar ? <aside className="gh-code-side">{sidebar}</aside> : null}
                  <div className="gh-code-main">{main}</div>
                </div>
              </>
            )}
          </ChangeReview>
        ) : (
          <>
            <div className="gh-mhead gh-code-head">
              <Github />
              <span className="gh-code-title">
                {pull.repo} · PR #{pull.number} · {pull.title}
              </span>
              <span className="sp" />
              {safeFilesUrl ? (
                <button
                  type="button"
                  className="gh-ibtn"
                  aria-label="Open files on GitHub"
                  title="Open files on GitHub"
                  onClick={() => openUrl(safeFilesUrl)}
                >
                  <ExternalLink />
                </button>
              ) : null}
              <button
                ref={closeRef}
                type="button"
                className="gh-ibtn"
                aria-label="Close code view"
                onClick={onClose}
              >
                <X />
              </button>
            </div>
            <div className="gh-code-state">
              {loading ? (
                <>
                  <LoaderCircle className="gh-spin" />
                  <span>Loading changed files…</span>
                </>
              ) : (
                <>
                  <span>{error ?? "Couldn’t load changed files."}</span>
                  <button type="button" className="gh-pill" onClick={fetchFiles}>
                    Try again
                  </button>
                </>
              )}
            </div>
          </>
        )}
      </div>
    </div>
  )
}
