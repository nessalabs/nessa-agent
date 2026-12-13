import {
  useCallback,
  useEffect,
  useMemo,
  useRef,
  useState,
  type PointerEvent as ReactPointerEvent,
} from "react"
import { createPortal } from "react-dom"
import { ChangesView as ChangeReview } from "@nessa-ui/react/change-review"
import type { DiffFileText } from "@nessa-ui/react/diff-file"
import { ExternalLink, Github, Image as ImageIcon, LoaderCircle, X } from "lucide-react"
import type { GithubPullFile } from "@nessa/client"
import { safeHttpsUrl, type GithubPullItem } from "../model/github-issues-model"
import { useGithubFeedGateway, useGithubOpenUrl } from "./github-issues-context"

interface LoadedPullFiles {
  readonly baseSha: string
  readonly headSha: string
  readonly files: readonly GithubPullFile[]
  readonly truncated: boolean
}

type ImagePreviewState =
  | { readonly state: "loading" }
  | {
      readonly state: "ready"
      readonly oldUrl: string | null
      readonly newUrl: string | null
    }
  | { readonly state: "error"; readonly message: string }

const MAX_CONCURRENT_FILE_FETCHES = 3
const MAX_FETCH_RETRIES = 3
const RETRY_BASE_DELAYS_MS = [300, 700, 1500] as const
const IMAGE_EXTENSIONS = [".png", ".jpg", ".jpeg", ".gif", ".webp", ".svg", ".avif"]

function isImagePath(path: string): boolean {
  const lower = path.toLowerCase()
  const base = lower.slice(lower.lastIndexOf("/") + 1)
  return IMAGE_EXTENSIONS.some((ext) => base.length > ext.length && base.endsWith(ext))
}

function retryDelayMs(attempt: number): number {
  const base = RETRY_BASE_DELAYS_MS[attempt] ?? 1500
  const jitter = Math.floor(Math.random() * Math.max(1, Math.floor(base * 0.35)))
  return base + jitter
}

function isRetryableSentence(sentence: string): boolean {
  const lower = sentence.toLowerCase()
  return (
    !lower.includes("unlock nessa") &&
    !lower.includes("connect github") &&
    !lower.includes("isn’t configured") &&
    !lower.includes("isn’t allowed")
  )
}

function waitMs(ms: number): Promise<void> {
  return new Promise((resolve) => {
    window.setTimeout(resolve, ms)
  })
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
  const [showImages, setShowImages] = useState(false)
  const [layout, setLayout] = useState<"unified" | "split">("unified")
  const [sidebarWidth, setSidebarWidth] = useState(300)
  const [reviewed, setReviewed] = useState<ReadonlySet<string>>(() => new Set())
  const [texts, setTexts] = useState<ReadonlyMap<string, DiffFileText>>(() => new Map())
  const [imagePreviews, setImagePreviews] = useState<
    ReadonlyMap<string, ImagePreviewState>
  >(() => new Map())
  const requestedRef = useRef<Set<string>>(new Set())
  const requestedImagesRef = useRef<Set<string>>(new Set())
  const retriedImagesRef = useRef<Set<string>>(new Set())
  const queueRef = useRef<string[]>([])
  const inFlightRef = useRef(0)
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
    requestedImagesRef.current.clear()
    retriedImagesRef.current.clear()
    queueRef.current = []
    inFlightRef.current = 0
    setTexts(new Map())
    setImagePreviews(new Map())
    setShowImages(false)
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

  const imageFiles = useMemo(
    () =>
      (loaded?.files ?? []).filter(
        (file) => isImagePath(file.path) || (file.oldPath && isImagePath(file.oldPath)),
      ),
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

  const pumpQueueRef = useRef<() => void>(() => {})

  const fetchOneQueued = useCallback(
    (path: string) => {
      const readPullFileText = gateway?.readPullFileText
      if (!loaded || !readPullFileText) return
      const file = filesByPath.get(path)
      if (!file) return
      inFlightRef.current += 1
      const run = async () => {
        const params = {
          repository: pull.fullRepo,
          path: file.path,
          ...(file.oldPath ? { oldPath: file.oldPath } : {}),
          ...(file.status !== "added" ? { baseSha: loaded.baseSha } : {}),
          ...(file.status !== "deleted" ? { headSha: loaded.headSha } : {}),
        }
        let outcome = await readPullFileText(params)
        for (let attempt = 0; attempt < MAX_FETCH_RETRIES; attempt += 1) {
          if (
            outcome.ok ||
            !mountedRef.current ||
            !isRetryableSentence(outcome.sentence)
          ) {
            break
          }
          await waitMs(retryDelayMs(attempt))
          if (!mountedRef.current) return
          outcome = await readPullFileText(params)
        }
        inFlightRef.current = Math.max(0, inFlightRef.current - 1)
        if (!mountedRef.current) return
        setTexts((prev) => {
          const next = new Map(prev)
          if (!outcome.ok) {
            next.set(path, {
              state: "error",
              message: outcome.sentence,
              retry: () => {
                requestedRef.current.delete(path)
                queueRef.current.unshift(path)
                setTexts((curr) => {
                  const m = new Map(curr)
                  m.set(path, { state: "loading" })
                  return m
                })
                pumpQueueRef.current()
              },
            })
            return next
          }
          const res = outcome.result
          if (res.state === "binary") {
            next.set(path, { state: "binary" })
          } else if (res.state === "tooLarge") {
            next.set(path, { state: "tooLarge", limit: res.limit ?? 65_536 })
          } else {
            next.set(path, {
              state: "ready",
              oldText: res.oldText ?? null,
              newText: res.newText ?? null,
            })
          }
          return next
        })
        pumpQueueRef.current()
      }
      void run()
    },
    [loaded, gateway, filesByPath, pull.fullRepo],
  )

  const pumpQueue = useCallback(() => {
    while (inFlightRef.current < MAX_CONCURRENT_FILE_FETCHES) {
      const nextPath = queueRef.current.shift()
      if (!nextPath) break
      fetchOneQueued(nextPath)
    }
  }, [fetchOneQueued])

  pumpQueueRef.current = pumpQueue

  const handleNeedTexts = useCallback(
    (paths: readonly string[]) => {
      if (!loaded) return
      const binaryUpdates: string[] = []
      const loadingUpdates: string[] = []
      for (const path of paths) {
        if (requestedRef.current.has(path)) continue
        const file = filesByPath.get(path)
        if (!file) continue
        requestedRef.current.add(path)
        if (file.binary) {
          binaryUpdates.push(path)
        } else {
          loadingUpdates.push(path)
          queueRef.current.push(path)
        }
      }
      if (binaryUpdates.length > 0 || loadingUpdates.length > 0) {
        setTexts((prev) => {
          const next = new Map(prev)
          for (const path of binaryUpdates) next.set(path, { state: "binary" })
          for (const path of loadingUpdates) next.set(path, { state: "loading" })
          return next
        })
      }
      pumpQueue()
    },
    [loaded, filesByPath, pumpQueue],
  )

  useEffect(() => {
    if (!loaded) return
    const nonBinaryPaths = loaded.files
      .filter((file) => !file.binary)
      .map((file) => file.path)
    if (nonBinaryPaths.length > 0) {
      handleNeedTexts(nonBinaryPaths)
    }
  }, [loaded, handleNeedTexts])

  const loadImagePreview = useCallback(
    (file: GithubPullFile, force = false) => {
      const readPullFileText = gateway?.readPullFileText
      if (!loaded || !readPullFileText) return
      if (!force && requestedImagesRef.current.has(file.path)) return
      requestedImagesRef.current.add(file.path)
      setImagePreviews((prev) => {
        const next = new Map(prev)
        next.set(file.path, { state: "loading" })
        return next
      })
      void readPullFileText({
        repository: pull.fullRepo,
        path: file.path,
        ...(file.oldPath ? { oldPath: file.oldPath } : {}),
        ...(file.status !== "added" ? { baseSha: loaded.baseSha } : {}),
        ...(file.status !== "deleted" ? { headSha: loaded.headSha } : {}),
      }).then((outcome) => {
        if (!mountedRef.current) return
        setImagePreviews((prev) => {
          const next = new Map(prev)
          if (!outcome.ok) {
            next.set(file.path, { state: "error", message: outcome.sentence })
            return next
          }
          const oldUrl = safeHttpsUrl(outcome.result.oldImageUrl) ?? null
          const newUrl = safeHttpsUrl(outcome.result.newImageUrl) ?? null
          if (!oldUrl && !newUrl) {
            next.set(file.path, {
              state: "error",
              message: "Image preview isn’t available for this file.",
            })
            return next
          }
          next.set(file.path, { state: "ready", oldUrl, newUrl })
          return next
        })
      })
    },
    [loaded, gateway, pull.fullRepo],
  )

  useEffect(() => {
    if (!showImages || !loaded) return
    for (const file of imageFiles) {
      loadImagePreview(file, false)
    }
  }, [showImages, loaded, imageFiles, loadImagePreview])

  const handleReviewedChange = useCallback((path: string, on: boolean) => {
    setReviewed((prev) => {
      const next = new Set(prev)
      if (on) next.add(path)
      else next.delete(path)
      return next
    })
  }, [])

  const startResize = useCallback(
    (event: ReactPointerEvent<HTMLDivElement>) => {
      event.preventDefault()
      const startX = event.clientX
      const startWidth = sidebarWidth
      const onMove = (moveEvent: PointerEvent) => {
        const next = Math.min(
          560,
          Math.max(200, startWidth + (moveEvent.clientX - startX)),
        )
        setSidebarWidth(next)
      }
      const onUp = () => {
        window.removeEventListener("pointermove", onMove)
        window.removeEventListener("pointerup", onUp)
      }
      window.addEventListener("pointermove", onMove)
      window.addEventListener("pointerup", onUp)
    },
    [sidebarWidth],
  )

  const safeFilesUrl = safeHttpsUrl(`${pull.url}/files`)

  const overlay = (
    <div
      className="gh-code-overlay"
      onClick={(event) => {
        if (event.target === event.currentTarget) onClose()
      }}
    >
      <div
        className="gh-code-frame"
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
            onModeChange={(nextMode) => {
              setShowImages(false)
              setMode(nextMode)
            }}
            layout={layout}
            onLayoutChange={setLayout}
          >
            {({ toolbar, sidebar, main }) => (
              <>
                <div className="gh-code-head">
                  <div className="gh-code-ident" title={pull.title}>
                    <Github className="size-4 shrink-0" />
                    <span>
                      {pull.repo} · #{pull.number}
                    </span>
                  </div>
                  <div className="gh-code-toolbar">{toolbar}</div>
                  <div className="gh-code-actions">
                    {imageFiles.length > 0 ? (
                      <button
                        type="button"
                        className={`gh-code-img-btn ${showImages ? "active" : ""}`}
                        aria-pressed={showImages}
                        onClick={() => setShowImages((prev) => !prev)}
                      >
                        <ImageIcon className="size-3.5" />
                        <span>Images ({imageFiles.length})</span>
                      </button>
                    ) : null}
                    {safeFilesUrl ? (
                      <button
                        type="button"
                        className="gh-code-ibtn"
                        aria-label="Open files on GitHub"
                        title="Open files on GitHub"
                        onClick={() => openUrl(safeFilesUrl)}
                      >
                        <ExternalLink className="size-4" />
                      </button>
                    ) : null}
                    <button
                      ref={closeRef}
                      type="button"
                      className="gh-code-ibtn"
                      aria-label="Close code view"
                      onClick={onClose}
                    >
                      <X className="size-4" />
                    </button>
                  </div>
                </div>
                {showImages ? (
                  <div className="gh-code-gallery">
                    {imageFiles.map((file) => {
                      const preview = imagePreviews.get(file.path)
                      return (
                        <section key={file.path} className="gh-code-img-card">
                          <header className="gh-code-img-head">
                            <span>{file.path}</span>
                            <span className="gh-code-img-status">{file.status}</span>
                          </header>
                          {!preview || preview.state === "loading" ? (
                            <div className="gh-code-img-note">
                              <LoaderCircle className="size-4 animate-spin" />
                              <span>Loading image…</span>
                            </div>
                          ) : preview.state === "error" ? (
                            <div className="gh-code-img-note">
                              <span>{preview.message}</span>
                              <button
                                type="button"
                                className="gh-code-retry"
                                onClick={() => loadImagePreview(file, true)}
                              >
                                Try again
                              </button>
                            </div>
                          ) : (
                            <div className="gh-code-img-pair">
                              {preview.oldUrl ? (
                                <div className="gh-code-img-pane">
                                  <span className="gh-code-img-label">Before</span>
                                  <img
                                    className="gh-code-img-el"
                                    src={preview.oldUrl}
                                    alt={`Before: ${file.path}`}
                                    onError={() => {
                                      const key = `old:${file.path}`
                                      if (retriedImagesRef.current.has(key)) return
                                      retriedImagesRef.current.add(key)
                                      loadImagePreview(file, true)
                                    }}
                                  />
                                </div>
                              ) : null}
                              {preview.newUrl ? (
                                <div className="gh-code-img-pane">
                                  <span className="gh-code-img-label">
                                    {preview.oldUrl ? "After" : "Added"}
                                  </span>
                                  <img
                                    className="gh-code-img-el"
                                    src={preview.newUrl}
                                    alt={`After: ${file.path}`}
                                    onError={() => {
                                      const key = `new:${file.path}`
                                      if (retriedImagesRef.current.has(key)) return
                                      retriedImagesRef.current.add(key)
                                      loadImagePreview(file, true)
                                    }}
                                  />
                                </div>
                              ) : null}
                            </div>
                          )}
                        </section>
                      )
                    })}
                  </div>
                ) : (
                  <div className="gh-code-body">
                    {sidebar ? (
                      <>
                        <aside
                          className="gh-code-side"
                          style={{ width: `${sidebarWidth}px` }}
                        >
                          {sidebar}
                        </aside>
                        <div
                          className="gh-code-resize"
                          role="separator"
                          aria-orientation="vertical"
                          aria-label="Resize files sidebar"
                          onPointerDown={startResize}
                        />
                      </>
                    ) : null}
                    <div className="gh-code-main">{main}</div>
                  </div>
                )}
              </>
            )}
          </ChangeReview>
        ) : (
          <>
            <div className="gh-code-head">
              <div className="gh-code-ident" title={pull.title}>
                <Github className="size-4 shrink-0" />
                <span>
                  {pull.repo} · #{pull.number}
                </span>
              </div>
              <div className="gh-code-actions">
                {safeFilesUrl ? (
                  <button
                    type="button"
                    className="gh-code-ibtn"
                    aria-label="Open files on GitHub"
                    title="Open files on GitHub"
                    onClick={() => openUrl(safeFilesUrl)}
                  >
                    <ExternalLink className="size-4" />
                  </button>
                ) : null}
                <button
                  ref={closeRef}
                  type="button"
                  className="gh-code-ibtn"
                  aria-label="Close code view"
                  onClick={onClose}
                >
                  <X className="size-4" />
                </button>
              </div>
            </div>
            <div className="gh-code-state">
              {loading ? (
                <>
                  <LoaderCircle className="size-5 animate-spin" />
                  <span>Loading changed files…</span>
                </>
              ) : (
                <>
                  <span>{error ?? "Couldn’t load changed files."}</span>
                  <button type="button" className="gh-code-retry" onClick={fetchFiles}>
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

  return typeof document !== "undefined" ? createPortal(overlay, document.body) : overlay
}
