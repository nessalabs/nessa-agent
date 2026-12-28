import {
  useCallback,
  useEffect,
  useMemo,
  useRef,
  useState,
  type CSSProperties,
  type DragEvent,
  type MouseEvent,
  type ReactNode,
} from "react"
import {
  Archive,
  Check,
  ChevronDown,
  ChevronUp,
  CircleDot,
  Eye,
  FileDiff,
  GitPullRequest,
  ListFilter,
  MessageCircle,
  Plus,
  RefreshCw,
  Search,
  Settings2,
  SlidersHorizontal,
  TriangleAlert,
  X,
} from "lucide-react"
import { useNow } from "../../../clock"
import { useVaultSettled } from "../../../vault"
import { desktopEventBus } from "../../adapters/desktop-event-bus"
import { openSettings } from "../../settings"
import {
  CHECKS_LABELS,
  DEFAULT_BUCKET_ORDER,
  DEFAULT_ISSUE_SHOW,
  DEFAULT_PR_SHOW,
  PR_BUCKETS,
  REVIEW_LABELS,
  bucketOf,
  findLinkedIssue,
  findLinkedPull,
  formatAge,
  groupItems,
  initialsOf,
  issueFilterFields,
  matchesFilters,
  pullFilterFields,
  removeFilterField,
  sortItems,
  toggleFilterValue,
  type FeedItem,
  type FeedKind,
  type FilterMap,
  type GithubFeedData,
  type GithubIssueItem,
  type GithubPullItem,
  type IssueGroupKey,
  type IssueShowFlags,
  type PrBucketId,
  type PrGroupKey,
  type PrShowFlags,
  type SortKey,
} from "../model/github-issues-model"
import { useGithubOpenUrl } from "./github-issues-context"
import { useGithubFeedGateway } from "./use-github-feed-gateway"
import { ChecksGlyph, GithubDetailModal, StateGlyph } from "./github-issues-modal"
import { GithubPullCode } from "./github-pull-code"
import {
  DisplayPopover,
  FilterPopover,
  PillsPopover,
  StatusPopover,
  computePopoverPos,
  type PopoverPos,
} from "./github-issues-popovers"
import "./github-issues.css"

type OpenPopover =
  | { readonly kind: "filter"; readonly pos: PopoverPos }
  | { readonly kind: "display"; readonly pos: PopoverPos }
  | { readonly kind: "pills"; readonly pos: PopoverPos }
  | { readonly kind: "status"; readonly key: string; readonly pos: PopoverPos }

type LoadState =
  | { readonly phase: "loading" }
  | { readonly phase: "ready"; readonly data: GithubFeedData }
  | {
      readonly phase: "error"
      readonly kind: "notConnected" | "vaultLocked" | "unavailable"
      readonly sentence: string
    }

export interface GithubIssuesViewProps {
  readonly initialData?: GithubFeedData
  readonly repositories?: readonly string[]
  readonly onNewIssue?: () => void
  readonly renderIssueThread?: (issue: GithubIssueItem) => ReactNode
  readonly renderPullReview?: (pull: GithubPullItem) => ReactNode
}

function rowDetail(item: FeedItem, nowMs: number): string {
  const open = item.state === "open" || item.state === "draft"
  const words = open ? "Opened" : item.state === "merged" ? "Merged" : "Closed"
  const age = formatAge(open ? item.createdAtMs : item.updatedAtMs, nowMs)
  const branch = item.kind === "issue" ? "" : `\n${item.branch}`
  return `${item.title}\n${words} ${age} ago by ${item.author}${branch}`
}

function Tags({ labels }: { labels: readonly string[] }) {
  if (labels.length === 0) return null
  return (
    <span className="gh-tags">
      <span className="gh-tag">{labels[0]}</span>
      {labels.length > 1 ? (
        <span
          className="gh-more"
          tabIndex={0}
          aria-label={`${labels.length - 1} more labels`}
          onClick={(e) => e.stopPropagation()}
        >
          <span className="gh-tag">+{labels.length - 1}</span>
          <span className="tip">
            {labels.slice(1).map((label) => (
              <span key={label} className="gh-tag">
                {label}
              </span>
            ))}
          </span>
        </span>
      ) : null}
    </span>
  )
}

function ReviewBadge({ pull }: { pull: GithubPullItem }) {
  if (pull.state !== "open") return null
  if (pull.review === "approved") {
    return (
      <span className="gh-rev ok" title={REVIEW_LABELS.approved}>
        <Check />
        <span>Approved</span>
      </span>
    )
  }
  if (pull.review === "changes") {
    return (
      <span className="gh-rev bad" title={REVIEW_LABELS.changes}>
        <FileDiff />
        <span>Changes</span>
      </span>
    )
  }
  return (
    <span className="gh-rev" title={REVIEW_LABELS.required}>
      <Eye />
      <span>Review</span>
    </span>
  )
}

export default function GithubIssuesView({
  initialData,
  repositories,
  onNewIssue,
  renderIssueThread,
  renderPullReview,
}: GithubIssuesViewProps) {
  const gateway = useGithubFeedGateway()
  const openUrl = useGithubOpenUrl()
  const nowMs = useNow(60_000)
  const vaultSettled = useVaultSettled()

  const [loadState, setLoadState] = useState<LoadState>(() => {
    const cached = initialData ?? gateway?.peek?.(repositories)
    return cached ? { phase: "ready", data: cached } : { phase: "loading" }
  })
  const [refreshing, setRefreshing] = useState(false)
  const requestIdRef = useRef(0)
  const mountedRef = useRef(true)

  useEffect(() => {
    mountedRef.current = true
    return () => {
      mountedRef.current = false
    }
  }, [])

  const [kind, setKind] = useState<FeedKind>("issue")
  const [query, setQuery] = useState("")
  const [showClosed, setShowClosed] = useState(false)
  const [bucket, setBucket] = useState<PrBucketId>("all")
  const [bucketOrder, setBucketOrder] = useState<readonly Exclude<PrBucketId, "all">[]>(
    () => [...DEFAULT_BUCKET_ORDER],
  )
  const [bucketHidden, setBucketHidden] = useState<
    ReadonlySet<Exclude<PrBucketId, "all">>
  >(() => new Set())
  const [draggingBucket, setDraggingBucket] = useState<Exclude<PrBucketId, "all"> | null>(
    null,
  )

  const [issueFilters, setIssueFilters] = useState<FilterMap>({})
  const [prFilters, setPrFilters] = useState<FilterMap>({})
  const [issueGroup, setIssueGroup] = useState<IssueGroupKey>("repo")
  const [prGroup, setPrGroup] = useState<PrGroupKey>("none")
  const [issueSort, setIssueSort] = useState<SortKey>("updated")
  const [prSort, setPrSort] = useState<SortKey>("updated")
  const [issueShow, setIssueShow] = useState<IssueShowFlags>(DEFAULT_ISSUE_SHOW)
  const [prShow, setPrShow] = useState<PrShowFlags>(DEFAULT_PR_SHOW)
  const [collapsed, setCollapsed] = useState<ReadonlySet<string>>(() => new Set())
  const [stuck, setStuck] = useState(false)
  const [popover, setPopover] = useState<OpenPopover | null>(null)
  const [modalRef, showModal] = useState<{
    readonly kind: FeedKind
    readonly key: string
  } | null>(null)

  const [codeOf, setCodeOf] = useState<string | null>(null)
  const [cameFromCode, setCameFromCode] = useState(false)
  const setModalRef = useCallback((ref: typeof modalRef) => {
    showModal(ref)
    setCameFromCode(false)
  }, [])

  const rootRef = useRef<HTMLDivElement>(null)
  const stickyRef = useRef<HTMLDivElement>(null)
  const filterBtnRef = useRef<HTMLButtonElement>(null)
  const displayBtnRef = useRef<HTMLButtonElement>(null)
  const pillsBtnRef = useRef<HTMLButtonElement>(null)

  const loadFeed = useCallback(
    async (isRefresh: boolean) => {
      if (!gateway) {
        if (!initialData) {
          setLoadState({
            phase: "error",
            kind: "unavailable",
            sentence: "GitHub feed is unavailable on this window.",
          })
        }
        return
      }
      const reqId = ++requestIdRef.current
      if (isRefresh) setRefreshing(true)
      else setLoadState({ phase: "loading" })
      const outcome = await gateway.read(repositories)
      if (!mountedRef.current || reqId !== requestIdRef.current) return
      setRefreshing(false)
      if (outcome.ok) {
        setLoadState({ phase: "ready", data: outcome.data })
      } else if (isRefresh && outcome.kind === "unavailable") {
        setLoadState((prev) =>
          prev.phase === "ready"
            ? prev
            : { phase: "error", kind: outcome.kind, sentence: outcome.sentence },
        )
      } else {
        setLoadState({
          phase: "error",
          kind: outcome.kind,
          sentence: outcome.sentence,
        })
      }
    },
    [gateway, initialData, repositories],
  )

  useEffect(() => {
    if (initialData) {
      setLoadState({ phase: "ready", data: initialData })
      return
    }
    const cached = gateway?.peek?.(repositories)
    if (cached) {
      setLoadState({ phase: "ready", data: cached })
      void loadFeed(true)
    } else {
      void loadFeed(false)
    }
  }, [gateway, initialData, loadFeed, repositories, vaultSettled])

  useEffect(() => {
    if (initialData) return
    const needsRetry =
      loadState.phase === "error" ||
      (loadState.phase === "ready" && loadState.data.repositories.length === 0)
    if (!needsRetry) return
    const retry = () => {
      void loadFeed(false)
    }
    const onVisible = () => {
      if (document.visibilityState === "visible") retry()
    }
    window.addEventListener("focus", retry)
    const stopSettingsClosed = desktopEventBus.on("close-settings", retry)
    document.addEventListener("visibilitychange", onVisible)
    return () => {
      window.removeEventListener("focus", retry)
      stopSettingsClosed()
      document.removeEventListener("visibilitychange", onVisible)
    }
  }, [initialData, loadState, loadFeed])

  const data = loadState.phase === "ready" ? loadState.data : null
  const issues = useMemo(() => data?.issues ?? [], [data])
  const pulls = useMemo(() => data?.pulls ?? [], [data])
  const viewerLogin = data?.viewerLogin ?? ""
  const leftOutIn = (kind === "issue" ? data?.moreIssuesIn : data?.morePullsIn) ?? []

  const iFields = useMemo(() => issueFilterFields(issues), [issues])
  const pFields = useMemo(
    () =>
      pullFilterFields(pulls, viewerLogin, [
        ...issues.map((i) => i.author),
        ...issues.flatMap((i) => (i.assignee ? [i.assignee] : [])),
      ]),
    [pulls, issues, viewerLogin],
  )

  const openIssueCount = useMemo(() => issues.filter((i) => i.open).length, [issues])
  const openPrCount = useMemo(() => pulls.filter((p) => p.open).length, [pulls])

  const filteredIssues = useMemo(
    () => issues.filter((i) => matchesFilters(i, query, issueFilters, iFields)),
    [issues, query, issueFilters, iFields],
  )
  const filteredPulls = useMemo(
    () => pulls.filter((p) => matchesFilters(p, query, prFilters, pFields)),
    [pulls, query, prFilters, pFields],
  )

  const openPullsAll = useMemo(() => filteredPulls.filter((p) => p.open), [filteredPulls])

  const openItems = useMemo<readonly FeedItem[]>(() => {
    if (kind === "issue") {
      return sortItems(
        filteredIssues.filter((i) => i.open),
        issueSort,
      )
    }
    const matchingBucket =
      bucket === "all"
        ? openPullsAll
        : openPullsAll.filter((p) => bucketOf(p, viewerLogin) === bucket)
    return sortItems(matchingBucket, prSort)
  }, [kind, filteredIssues, issueSort, bucket, openPullsAll, viewerLogin, prSort])

  const closedItems = useMemo<readonly FeedItem[]>(() => {
    if (kind === "issue") {
      return sortItems(
        filteredIssues.filter((i) => !i.open),
        issueSort,
      )
    }
    if (bucket !== "all") return []
    return sortItems(
      filteredPulls.filter((p) => !p.open),
      prSort,
    )
  }, [kind, filteredIssues, issueSort, bucket, filteredPulls, prSort])

  const groupedOpen = useMemo(
    () => groupItems(openItems, kind === "issue" ? issueGroup : prGroup, kind),
    [openItems, kind, issueGroup, prGroup],
  )

  const visibleList = useMemo<readonly FeedItem[]>(() => {
    const out: FeedItem[] = []
    const seen = new Set<string>()
    const add = (items: readonly FeedItem[]) => {
      for (const item of items) {
        if (!seen.has(item.key)) {
          seen.add(item.key)
          out.push(item)
        }
      }
    }
    for (const [name, arr] of groupedOpen) {
      if (!collapsed.has(`${kind}:open:${name}`)) add(arr)
    }
    if (showClosed && closedItems.length > 0) {
      const closedName = kind === "issue" ? "Closed" : "Merged & closed"
      if (!collapsed.has(`${kind}:closed:${closedName}`)) add(closedItems)
    }
    return out
  }, [groupedOpen, collapsed, kind, showClosed, closedItems])

  const modalItem = useMemo<FeedItem | null>(() => {
    if (!modalRef) return null
    if (modalRef.kind === "issue") {
      return issues.find((i) => i.key === modalRef.key) ?? null
    }
    return pulls.find((p) => p.key === modalRef.key) ?? null
  }, [modalRef, issues, pulls])
  const codeShown = modalItem?.kind === "pr" && codeOf === modalItem.key

  const openPopoverAt = useCallback(
    (
      nextKind: OpenPopover["kind"],
      anchor: HTMLElement | null,
      width: number,
      statusKey?: string,
    ) => {
      const container = rootRef.current
      if (!container || !anchor) return
      const pos = computePopoverPos(container, anchor, width, 320)
      if (nextKind === "status" && statusKey) {
        setPopover((prev) =>
          prev?.kind === "status" && prev.key === statusKey
            ? null
            : { kind: "status", key: statusKey, pos },
        )
      } else if (nextKind === "filter") {
        setPopover((prev) => (prev?.kind === "filter" ? null : { kind: "filter", pos }))
      } else if (nextKind === "display") {
        setPopover((prev) => (prev?.kind === "display" ? null : { kind: "display", pos }))
      } else if (nextKind === "pills") {
        setPopover((prev) => (prev?.kind === "pills" ? null : { kind: "pills", pos }))
      }
    },
    [],
  )

  useEffect(() => {
    const onResize = () => setPopover(null)
    window.addEventListener("resize", onResize)
    return () => window.removeEventListener("resize", onResize)
  }, [])

  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      const target = document.activeElement
      const typing =
        target instanceof HTMLInputElement || target instanceof HTMLTextAreaElement
      if (e.defaultPrevented || codeShown) return
      if (modalItem) {
        if (e.key === "Escape") {
          e.preventDefault()
          setModalRef(null)
          return
        }
        if (typing) return
        const idx = visibleList.findIndex((i) => i.key === modalItem.key)
        const nextItem = idx >= 0 ? visibleList[idx + 1] : undefined
        const prevItem = idx > 0 ? visibleList[idx - 1] : undefined
        if (e.key.toLowerCase() === "j" && nextItem) {
          e.preventDefault()
          setModalRef({ kind: nextItem.kind, key: nextItem.key })
        } else if (e.key.toLowerCase() === "k" && prevItem) {
          e.preventDefault()
          setModalRef({ kind: prevItem.kind, key: prevItem.key })
        }
        return
      }
      if (e.key === "Escape" && popover) {
        e.preventDefault()
        setPopover(null)
        return
      }
      if (
        !typing &&
        e.key.toLowerCase() === "f" &&
        !e.metaKey &&
        !e.ctrlKey &&
        !e.altKey
      ) {
        e.preventDefault()
        openPopoverAt("filter", filterBtnRef.current, 280)
      }
    }
    window.addEventListener("keydown", onKeyDown)
    return () => window.removeEventListener("keydown", onKeyDown)
  }, [codeShown, modalItem, setModalRef, visibleList, popover, openPopoverAt])

  const activeFilters = kind === "issue" ? issueFilters : prFilters
  const activeFilterEntries = Object.entries(activeFilters).filter(
    ([, vals]) => vals.length > 0,
  )

  const handleToggleFilter = (fieldId: string, value: string) => {
    if (kind === "issue") {
      setIssueFilters((prev) => toggleFilterValue(prev, fieldId, value))
    } else {
      setPrFilters((prev) => toggleFilterValue(prev, fieldId, value))
    }
  }

  const handleRemoveFilter = (fieldId: string) => {
    if (kind === "issue") {
      setIssueFilters((prev) => removeFilterField(prev, fieldId))
    } else {
      setPrFilters((prev) => removeFilterField(prev, fieldId))
    }
  }

  const clearAllFilters = () => {
    if (kind === "issue") setIssueFilters({})
    else setPrFilters({})
    setQuery("")
  }

  const toggleGroupCollapsed = (groupName: string, isClosedGroup: boolean) => {
    const key = `${kind}:${isClosedGroup ? "closed" : "open"}:${groupName}`
    setCollapsed((prev) => {
      const next = new Set(prev)
      if (next.has(key)) next.delete(key)
      else next.add(key)
      return next
    })
  }

  const handleMoveBucket = (id: Exclude<PrBucketId, "all">, delta: -1 | 1) => {
    setBucketOrder((prev) => {
      const idx = prev.indexOf(id)
      const nextIdx = idx + delta
      if (idx < 0 || nextIdx < 0 || nextIdx >= prev.length) return prev
      const copy = [...prev]
      const current = copy[idx]
      const swapped = copy[nextIdx]
      if (current === undefined || swapped === undefined) return prev
      copy[nextIdx] = current
      copy[idx] = swapped
      return copy
    })
  }

  const handleToggleBucketHidden = (id: Exclude<PrBucketId, "all">) => {
    setBucketHidden((prev) => {
      const next = new Set(prev)
      if (next.has(id)) {
        next.delete(id)
      } else {
        next.add(id)
        if (bucket === id) setBucket("all")
      }
      return next
    })
  }

  const handleResetBuckets = () => {
    setBucketOrder([...DEFAULT_BUCKET_ORDER])
    setBucketHidden(new Set())
  }

  const handleBucketDragStart = (
    e: DragEvent<HTMLButtonElement>,
    id: Exclude<PrBucketId, "all">,
  ) => {
    setDraggingBucket(id)
    setPopover(null)
    e.dataTransfer.effectAllowed = "move"
    e.dataTransfer.setData("text/plain", id)
  }

  const handleBucketDragOver = (
    e: DragEvent<HTMLButtonElement>,
    targetId: Exclude<PrBucketId, "all">,
  ) => {
    if (!draggingBucket || draggingBucket === targetId) return
    e.preventDefault()
    const rect = e.currentTarget.getBoundingClientRect()
    const after = e.clientX > rect.left + rect.width / 2
    setBucketOrder((prev) => {
      const copy = prev.filter((b) => b !== draggingBucket)
      const targetIdx = copy.indexOf(targetId)
      if (targetIdx < 0) return prev
      copy.splice(targetIdx + (after ? 1 : 0), 0, draggingBucket)
      return copy
    })
  }

  const bucketCount = useCallback(
    (id: PrBucketId) =>
      id === "all"
        ? openPullsAll.length
        : openPullsAll.filter((p) => bucketOf(p, viewerLogin) === id).length,
    [openPullsAll, viewerLogin],
  )

  const visibleBuckets = useMemo(() => {
    const byId = new Map(PR_BUCKETS.map((b) => [b.id, b]))
    const ordered: PrBucketId[] = [
      "all",
      ...bucketOrder.filter((b) => !bucketHidden.has(b) || b === bucket),
    ]
    return ordered
      .map((id) => byId.get(id))
      .filter(
        (meta): meta is (typeof PR_BUCKETS)[number] =>
          meta !== undefined &&
          (meta.id === "all" || meta.id === bucket || bucketCount(meta.id) > 0),
      )
  }, [bucketOrder, bucketHidden, bucket, bucketCount])

  const handleNewIssue = () => {
    if (onNewIssue) {
      onNewIssue()
      return
    }
    const firstRepo = data?.repositories[0]
    if (firstRepo) {
      openUrl(`https://github.com/${firstRepo}/issues/new`)
    }
  }

  const renderRow = (item: FeedItem) => {
    const groupBy = kind === "issue" ? issueGroup : prGroup
    const showRepo = kind === "issue" ? issueShow.repo : prShow.repo
    const repoPart =
      showRepo && groupBy !== "repo" ? `${item.repo} #${item.number}` : `#${item.number}`

    return (
      <div
        key={item.key}
        className="gh-row"
        role="button"
        tabIndex={0}
        onClick={() => {
          setPopover(null)
          setModalRef({ kind: item.kind, key: item.key })
        }}
        onKeyDown={(e) => {
          if (e.target === e.currentTarget && (e.key === "Enter" || e.key === " ")) {
            e.preventDefault()
            setPopover(null)
            setModalRef({ kind: item.kind, key: item.key })
          }
        }}
      >
        <StateGlyph item={item} />
        <span className="gh-main-col">
          <span className="gh-sub">{repoPart}</span>
          <span className="gh-title" title={rowDetail(item, nowMs)}>
            {item.title}
          </span>
        </span>

        <span className="gh-meta">
          {item.kind === "issue" ? (
            <>
              {issueShow.labels ? <Tags labels={item.labels} /> : null}
              {item.linkedPr ? (
                <span className="ic" title={`Linked ${item.linkedPr}`}>
                  <GitPullRequest />
                </span>
              ) : null}
              {issueShow.comments && item.comments > 0 ? (
                <span className="ic cm">
                  <MessageCircle />
                  {item.comments}
                </span>
              ) : null}
              {issueShow.assignee ? (
                item.assignee ? (
                  <span className="gh-av" title={item.assignee}>
                    {initialsOf(item.assignee)}
                  </span>
                ) : (
                  <span className="gh-av none" aria-hidden="true" />
                )
              ) : null}
            </>
          ) : (
            <>
              {prShow.review ? <ReviewBadge pull={item} /> : null}
              {item.open && (prShow.checks || (prShow.conflicts && item.hasConflicts)) ? (
                <button
                  type="button"
                  className="gh-ckbtn"
                  aria-haspopup="dialog"
                  aria-expanded={popover?.kind === "status" && popover.key === item.key}
                  aria-label={`${[
                    prShow.checks ? CHECKS_LABELS[item.checks] : "",
                    prShow.conflicts && item.hasConflicts ? "merge conflicts" : "",
                  ]
                    .filter(Boolean)
                    .join(", ")}. Show details`}
                  onClick={(e: MouseEvent<HTMLButtonElement>) => {
                    e.stopPropagation()
                    openPopoverAt("status", e.currentTarget, 320, item.key)
                  }}
                >
                  {prShow.conflicts && item.hasConflicts ? (
                    <TriangleAlert className="gh-cf" />
                  ) : null}
                  {prShow.checks ? <ChecksGlyph status={item.checks} /> : null}
                </button>
              ) : null}
              {prShow.comments && item.comments > 0 ? (
                <span className="ic cm">
                  <MessageCircle />
                  {item.comments}
                </span>
              ) : null}
              <span className="gh-av" title={item.author}>
                {initialsOf(item.author)}
              </span>
            </>
          )}
          <span className="gh-meta-age">{formatAge(item.updatedAtMs, nowMs)}</span>
        </span>
      </div>
    )
  }

  const renderGroup = (name: string, arr: readonly FeedItem[], isClosedGroup = false) => {
    const isCollapsed = collapsed.has(
      `${kind}:${isClosedGroup ? "closed" : "open"}:${name}`,
    )
    const noHead = (kind === "issue" ? issueGroup : prGroup) === "none" && !isClosedGroup
    return (
      <section
        key={`${isClosedGroup ? "closed-" : ""}${name}`}
        className={`gh-group ${isClosedGroup ? "closed-group" : ""} ${isCollapsed ? "collapsed" : ""}`}
      >
        {!noHead ? (
          <button
            type="button"
            className="gh-ghead"
            aria-expanded={!isCollapsed}
            onClick={() => toggleGroupCollapsed(name, isClosedGroup)}
          >
            <span className="t">{name}</span>
            <span className="n">{arr.length}</span>
            <ChevronDown className="chev" />
          </button>
        ) : null}
        {!isCollapsed ? (
          <div className={`gh-rows ${noHead ? "no-head" : ""}`}>{arr.map(renderRow)}</div>
        ) : null}
      </section>
    )
  }

  const statusPull =
    popover?.kind === "status" ? (pulls.find((p) => p.key === popover.key) ?? null) : null

  const popoverStyle: CSSProperties | undefined = popover
    ? {
        top: popover.pos.top,
        left: popover.pos.left,
        maxHeight: popover.pos.maxHeight,
      }
    : undefined

  const modalLinkedItem = modalItem
    ? modalItem.kind === "issue"
      ? findLinkedPull(modalItem, pulls)
      : findLinkedIssue(modalItem, issues)
    : null

  return (
    <div
      ref={rootRef}
      className="gh-issues-root"
      onClick={() => {
        if (popover) setPopover(null)
      }}
      onScroll={(e) => {
        if (e.target !== rootRef.current) return
        const root = rootRef.current
        const sticky = stickyRef.current
        if (root && sticky) {
          setStuck(
            sticky.getBoundingClientRect().top <= root.getBoundingClientRect().top + 1 &&
              root.scrollTop > 0,
          )
        }
        if (popover) setPopover(null)
      }}
    >
      <div className="gh-inner">
        <div className="gh-head">
          <h1>{kind === "issue" ? "Issues" : "Pull requests"}</h1>
          <div className="gh-head-actions">
            {gateway ? (
              <button
                type="button"
                className="gh-ghost icon"
                data-tip="Refresh"
                aria-label="Refresh GitHub feed"
                disabled={refreshing}
                onClick={() => void loadFeed(true)}
              >
                <RefreshCw className={refreshing ? "gh-spin" : undefined} />
              </button>
            ) : null}
            {kind === "issue" ? (
              <button type="button" className="gh-pill" onClick={handleNewIssue}>
                <Plus />
                New issue
              </button>
            ) : null}
          </div>
        </div>

        <div ref={stickyRef} className={`gh-sticky ${stuck ? "stuck" : ""}`}>
          <div className="gh-bar">
            <div className="gh-seg" role="group" aria-label="Type">
              <button
                type="button"
                aria-pressed={kind === "issue"}
                onClick={() => {
                  setKind("issue")
                  setShowClosed(false)
                  setPopover(null)
                }}
              >
                <CircleDot />
                Issues <span className="n">{openIssueCount}</span>
              </button>
              <button
                type="button"
                aria-pressed={kind === "pr"}
                aria-label="Pull requests"
                onClick={() => {
                  setKind("pr")
                  setShowClosed(false)
                  setPopover(null)
                }}
              >
                <GitPullRequest />
                <span className="lg">Pull requests</span>
                <span className="sm">PRs</span> <span className="n">{openPrCount}</span>
              </button>
            </div>

            <div className="gh-tools">
              <label className="gh-search">
                <Search />
                <input
                  value={query}
                  placeholder={
                    kind === "issue" ? "Search issues" : "Search pull requests"
                  }
                  aria-label="Search"
                  onChange={(e) => setQuery(e.target.value)}
                />
              </label>

              <button
                ref={filterBtnRef}
                type="button"
                className="gh-ghost icon"
                data-tip="Filter"
                aria-expanded={popover?.kind === "filter"}
                aria-label="Filter"
                onClick={(e) => {
                  e.stopPropagation()
                  openPopoverAt("filter", filterBtnRef.current, 280)
                }}
              >
                <ListFilter />
                <span className="lbl">Filter</span>
                {activeFilterEntries.length > 0 ? <span className="dot" /> : null}
              </button>

              <button
                ref={displayBtnRef}
                type="button"
                className="gh-ghost icon"
                data-tip="Display"
                aria-expanded={popover?.kind === "display"}
                aria-label="Display"
                onClick={(e) => {
                  e.stopPropagation()
                  openPopoverAt("display", displayBtnRef.current, 280)
                }}
              >
                <SlidersHorizontal />
                <span className="lbl">Display</span>
              </button>
            </div>
          </div>

          {kind === "pr" ? (
            <div className="gh-buckets" role="group" aria-label="Review state">
              {visibleBuckets.map((meta) => {
                const draggable = meta.id !== "all"
                return (
                  <button
                    key={meta.id}
                    type="button"
                    className={`gh-bk ${draggingBucket === meta.id ? "dragging" : ""}`}
                    draggable={draggable}
                    aria-pressed={bucket === meta.id}
                    onClick={() => setBucket(meta.id)}
                    onDragStart={
                      draggable
                        ? (e) =>
                            handleBucketDragStart(
                              e,
                              meta.id as Exclude<PrBucketId, "all">,
                            )
                        : undefined
                    }
                    onDragOver={
                      draggable
                        ? (e) =>
                            handleBucketDragOver(e, meta.id as Exclude<PrBucketId, "all">)
                        : undefined
                    }
                    onDragEnd={draggable ? () => setDraggingBucket(null) : undefined}
                  >
                    {meta.dot ? (
                      <span className="d" style={{ background: meta.dot }} />
                    ) : null}
                    {meta.label}
                    <span className="c">{bucketCount(meta.id)}</span>
                  </button>
                )
              })}
              <button
                ref={pillsBtnRef}
                type="button"
                className="gh-bk-edit"
                aria-label="Arrange pills"
                title="Arrange pills"
                aria-haspopup="dialog"
                aria-expanded={popover?.kind === "pills"}
                onClick={(e) => {
                  e.stopPropagation()
                  openPopoverAt("pills", pillsBtnRef.current, 320)
                }}
              >
                <Settings2 />
              </button>
            </div>
          ) : null}

          {activeFilterEntries.length > 0 ? (
            <div className="gh-chips">
              {activeFilterEntries.map(([fieldId, vals]) => {
                const spec =
                  kind === "issue"
                    ? iFields.find((f) => f.id === fieldId)
                    : pFields.find((f) => f.id === fieldId)
                if (!spec) return null
                return (
                  <span key={fieldId} className="gh-chip">
                    {spec.label} <b>{vals.map((v) => spec.format(v)).join(", ")}</b>
                    <button
                      type="button"
                      aria-label={`Remove ${spec.label} filter`}
                      onClick={() => handleRemoveFilter(fieldId)}
                    >
                      <X />
                    </button>
                  </span>
                )
              })}
              {activeFilterEntries.length > 1 ? (
                <button type="button" className="gh-clear" onClick={clearAllFilters}>
                  Clear all
                </button>
              ) : null}
            </div>
          ) : null}
        </div>

        <div className="gh-list">
          {loadState.phase === "loading" ? (
            <div className="gh-empty">
              <span>Loading GitHub issues and pull requests…</span>
            </div>
          ) : loadState.phase === "error" ? (
            <div className="gh-empty">
              <span>{loadState.sentence}</span>
              {loadState.kind === "notConnected" ? (
                <button
                  type="button"
                  className="gh-pill"
                  onClick={() => openSettings("accounts")}
                >
                  Open GitHub settings
                </button>
              ) : (
                <button
                  type="button"
                  className="gh-ghost"
                  onClick={() => void loadFeed(false)}
                >
                  Try again
                </button>
              )}
            </div>
          ) : loadState.phase === "ready" &&
            !initialData &&
            loadState.data.repositories.length === 0 ? (
            <div className="gh-empty">
              <span>No repositories enabled yet. Choose them on GitHub.</span>
              <button
                type="button"
                className="gh-pill"
                onClick={() =>
                  openUrl("https://github.com/apps/nessalabs/installations/new")
                }
              >
                Choose repositories on GitHub
              </button>
            </div>
          ) : openItems.length > 0 ? (
            groupedOpen.map(([groupName, arr]) => renderGroup(groupName, arr))
          ) : (
            <div className="gh-empty">
              <span>Nothing open matches these filters.</span>
              {activeFilterEntries.length > 0 || query ? (
                <button type="button" className="gh-clear" onClick={clearAllFilters}>
                  Clear filters
                </button>
              ) : null}
            </div>
          )}

          {leftOutIn.length > 0 ? (
            <div className="gh-md-note center">
              {leftOutIn.length > 1 ? "Open the rest on GitHub:" : null}
              {leftOutIn.map((repository) => (
                <button
                  key={repository}
                  type="button"
                  className="gh-inline"
                  onClick={() =>
                    openUrl(
                      `https://github.com/${repository}/${kind === "issue" ? "issues" : "pulls"}`,
                    )
                  }
                >
                  {leftOutIn.length > 1 ? repository : "Open the rest on GitHub"}
                </button>
              ))}
            </div>
          ) : null}

          {loadState.phase === "ready" && closedItems.length > 0 ? (
            <>
              {showClosed
                ? renderGroup(
                    kind === "issue" ? "Closed" : "Merged & closed",
                    closedItems,
                    true,
                  )
                : null}
              <button
                type="button"
                className="gh-reveal"
                onClick={() => setShowClosed((prev) => !prev)}
              >
                {showClosed ? <ChevronUp /> : <Archive />}
                {showClosed
                  ? "Hide closed"
                  : `Show ${closedItems.length} ${kind === "issue" ? "closed" : "merged & closed"}`}
              </button>
            </>
          ) : null}
        </div>
      </div>

      {popover?.kind === "filter" && popoverStyle ? (
        kind === "issue" ? (
          <FilterPopover
            fields={iFields}
            items={issues}
            filters={issueFilters}
            style={popoverStyle}
            onToggleValue={handleToggleFilter}
          />
        ) : (
          <FilterPopover
            fields={pFields}
            items={pulls}
            filters={prFilters}
            style={popoverStyle}
            onToggleValue={handleToggleFilter}
          />
        )
      ) : null}

      {popover?.kind === "display" && popoverStyle ? (
        <DisplayPopover
          kind={kind}
          issueGroup={issueGroup}
          prGroup={prGroup}
          sort={kind === "issue" ? issueSort : prSort}
          issueShow={issueShow}
          prShow={prShow}
          style={popoverStyle}
          onChangeIssueGroup={(g) => {
            setIssueGroup(g)
            setCollapsed(new Set())
          }}
          onChangePrGroup={(g) => {
            setPrGroup(g)
            setCollapsed(new Set())
          }}
          onChangeSort={(s) => {
            if (kind === "issue") setIssueSort(s)
            else setPrSort(s)
          }}
          onToggleIssueShow={(key) =>
            setIssueShow((prev) => ({ ...prev, [key]: !prev[key] }))
          }
          onTogglePrShow={(key) => setPrShow((prev) => ({ ...prev, [key]: !prev[key] }))}
        />
      ) : null}

      {popover?.kind === "status" && statusPull && popoverStyle ? (
        <StatusPopover
          key={statusPull.key}
          pull={statusPull}
          style={popoverStyle}
          onOpenPull={(key) => {
            setPopover(null)
            const found = pulls.find((p) => p.key === key)
            if (found) setModalRef({ kind: found.kind, key: found.key })
          }}
        />
      ) : null}

      {popover?.kind === "pills" && popoverStyle ? (
        <PillsPopover
          bucketOrder={bucketOrder}
          bucketHidden={bucketHidden}
          style={popoverStyle}
          onMove={handleMoveBucket}
          onToggleHidden={handleToggleBucketHidden}
          onReset={handleResetBuckets}
        />
      ) : null}

      {modalItem?.kind === "pr" && codeOf === modalItem.key ? (
        <GithubPullCode
          key={modalItem.key}
          pull={modalItem}
          onClose={() => {
            setCodeOf(null)
            setCameFromCode(true)
          }}
        />
      ) : modalItem ? (
        <GithubDetailModal
          key={modalItem.key}
          item={modalItem}
          viewerLogin={viewerLogin}
          nowMs={nowMs}
          linkedItem={modalLinkedItem}
          startOnCode={cameFromCode}
          onSeeCode={(pull) => setCodeOf(pull.key)}
          onClose={() => setModalRef(null)}
          onJump={(target) => setModalRef({ kind: target.kind, key: target.key })}
          renderIssueThread={renderIssueThread}
          renderPullReview={renderPullReview}
        />
      ) : null}
    </div>
  )
}
