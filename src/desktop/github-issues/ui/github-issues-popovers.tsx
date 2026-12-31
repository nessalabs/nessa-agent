import { useEffect, useRef, useState, type CSSProperties } from "react"
import {
  ArrowDown,
  ArrowDownUp,
  ArrowRight,
  ArrowUp,
  ArrowUpRight,
  Check,
  ChevronDown,
  ChevronLeft,
  ChevronRight,
  ChevronUp,
  CircleCheck,
  CircleX,
  Eye,
  EyeOff,
  FolderGit2,
  GitPullRequest,
  GitPullRequestDraft,
  ListChecks,
  LoaderCircle,
  PenLine,
  RotateCcw,
  Rows3,
  Search,
  Tag,
  TriangleAlert,
  User,
  UserCheck,
} from "lucide-react"
import {
  CHECKS_LABELS,
  DEFAULT_BUCKET_ORDER,
  ISSUE_GROUP_LABELS,
  PR_BUCKETS,
  PR_GROUP_LABELS,
  SORT_LABELS,
  formatDuration,
  type FeedItem,
  type FeedKind,
  type FilterFieldIcon,
  type FilterFieldSpec,
  type FilterMap,
  type GithubPullItem,
  type IssueGroupKey,
  type IssueShowFlags,
  type PrBucketId,
  type PrGroupKey,
  type PrShowFlags,
  type SortKey,
} from "../model/github-issues-model"
import { safeHttpsUrl } from "../model/safe-https-url"
import { composing } from "../../../dom/composing"

export interface PopoverPos {
  readonly top: number
  readonly left: number
  readonly maxHeight: number
}

export function computePopoverPos(
  container: HTMLElement,
  anchor: HTMLElement,
  popoverWidth: number,
  popoverHeight: number,
): PopoverPos {
  const m = container.getBoundingClientRect()
  const b = anchor.getBoundingClientRect()
  const left = Math.max(
    12,
    Math.min(b.right - m.left - popoverWidth, container.clientWidth - popoverWidth - 12),
  )
  const below = m.bottom - b.bottom - 20
  const above = b.top - m.top - 20
  const up = popoverHeight > below && above > below
  const maxHeight = Math.max(160, up ? above : below)
  const shownHeight = Math.min(popoverHeight, maxHeight)
  const top =
    (up ? b.top - m.top - 8 - shownHeight : b.bottom - m.top + 8) + container.scrollTop
  return { top, left, maxHeight }
}

function FieldIcon({ icon }: { icon: FilterFieldIcon }) {
  switch (icon) {
    case "repo":
      return <FolderGit2 className="ico" />
    case "label":
      return <Tag className="ico" />
    case "assignee":
      return <User className="ico" />
    case "author":
      return <PenLine className="ico" />
    case "pr":
      return <GitPullRequest className="ico" />
    case "review":
      return <Eye className="ico" />
    case "reviewer":
      return <UserCheck className="ico" />
    case "checks":
      return <ListChecks className="ico" />
    case "conflicts":
      return <TriangleAlert className="ico" />
    case "draft":
      return <GitPullRequestDraft className="ico" />
  }
}

export function FilterPopover<T extends FeedItem>({
  fields,
  items,
  filters,
  style,
  onToggleValue,
}: {
  fields: readonly FilterFieldSpec<T>[]
  items: readonly T[]
  filters: FilterMap
  style: CSSProperties
  onToggleValue: (fieldId: string, value: string) => void
}) {
  const [selectedFieldId, setSelectedFieldId] = useState<string | null>(null)
  const [term, setTerm] = useState("")
  const inputRef = useRef<HTMLInputElement>(null)

  useEffect(() => {
    inputRef.current?.focus()
  }, [selectedFieldId])

  const activeField = selectedFieldId
    ? (fields.find((f) => f.id === selectedFieldId) ?? null)
    : null

  const filteredFields = activeField
    ? []
    : fields.filter((f) => f.label.toLowerCase().includes(term.toLowerCase()))

  const filteredValues = activeField
    ? activeField
        .values()
        .filter((v) => activeField.format(v).toLowerCase().includes(term.toLowerCase()))
    : []

  const selectedSet =
    activeField && Object.hasOwn(filters, activeField.id)
      ? (filters[activeField.id] ?? [])
      : []

  return (
    <div
      className="gh-pop"
      role="dialog"
      aria-label="Filter"
      style={style}
      onClick={(e) => e.stopPropagation()}
    >
      <label className="pin">
        {activeField ? (
          <button
            type="button"
            className="gh-back"
            aria-label="Back"
            onClick={() => {
              setSelectedFieldId(null)
              setTerm("")
            }}
          >
            <ChevronLeft />
          </button>
        ) : (
          <Search />
        )}
        <input
          ref={inputRef}
          value={term}
          placeholder={activeField ? `${activeField.label}…` : "Filter by…"}
          onChange={(e) => setTerm(e.target.value)}
          onKeyDown={(e) => {
            if (composing(e)) return
            if (e.key === "Backspace" && activeField && !term) {
              setSelectedFieldId(null)
            } else if (e.key === "Enter") {
              if (!activeField && filteredFields[0]) {
                setSelectedFieldId(filteredFields[0].id)
                setTerm("")
              } else if (activeField && filteredValues[0]) {
                onToggleValue(activeField.id, filteredValues[0])
              }
            }
          }}
        />
        {!activeField ? <span className="gh-kbd">F</span> : null}
      </label>

      {!activeField ? (
        filteredFields.length > 0 ? (
          filteredFields.map((field) => {
            const count = Object.hasOwn(filters, field.id)
              ? (filters[field.id]?.length ?? 0)
              : 0
            return (
              <button
                key={field.id}
                type="button"
                className="item"
                onClick={() => {
                  setSelectedFieldId(field.id)
                  setTerm("")
                }}
              >
                <FieldIcon icon={field.icon} />
                {field.label}
                <span className="val">
                  {count > 0 ? count : ""}
                  <ChevronRight />
                </span>
              </button>
            )
          })
        ) : (
          <div className="ptitle">No matching fields</div>
        )
      ) : filteredValues.length > 0 ? (
        filteredValues.map((val) => {
          const on = selectedSet.includes(val)
          const openCount = items.filter(
            (i) => i.open && activeField.get(i).includes(val),
          ).length
          return (
            <button
              key={val}
              type="button"
              className="item"
              onClick={() => onToggleValue(activeField.id, val)}
            >
              <span className={`gh-check ${on ? "on" : ""}`}>
                {on ? <Check /> : null}
              </span>
              {activeField.format(val)}
              <span className="val">{openCount}</span>
            </button>
          )
        })
      ) : (
        <div className="ptitle">No matching {activeField.label.toLowerCase()}s</div>
      )}
    </div>
  )
}

export function DisplayPopover({
  kind,
  issueGroup,
  prGroup,
  sort,
  issueShow,
  prShow,
  style,
  onChangeIssueGroup,
  onChangePrGroup,
  onChangeSort,
  onToggleIssueShow,
  onTogglePrShow,
}: {
  kind: FeedKind
  issueGroup: IssueGroupKey
  prGroup: PrGroupKey
  sort: SortKey
  issueShow: IssueShowFlags
  prShow: PrShowFlags
  style: CSSProperties
  onChangeIssueGroup: (g: IssueGroupKey) => void
  onChangePrGroup: (g: PrGroupKey) => void
  onChangeSort: (s: SortKey) => void
  onToggleIssueShow: (key: keyof IssueShowFlags) => void
  onTogglePrShow: (key: keyof PrShowFlags) => void
}) {
  const [sub, setSub] = useState<"group" | "sort" | null>(null)

  const issueShowRows: readonly [keyof IssueShowFlags, string][] = [
    ["labels", "Labels"],
    ["comments", "Comments"],
    ["assignee", "Assignee"],
    ["repo", "Repository"],
  ]
  const prShowRows: readonly [keyof PrShowFlags, string][] = [
    ["checks", "Checks"],
    ["conflicts", "Merge conflicts"],
    ["review", "Review status"],
    ["comments", "Comments"],
    ["repo", "Repository"],
  ]

  return (
    <div
      className="gh-pop"
      role="dialog"
      aria-label="Display options"
      style={style}
      onClick={(e) => e.stopPropagation()}
    >
      {sub === "group" ? (
        <>
          <button type="button" className="item gh-back" onClick={() => setSub(null)}>
            <ChevronLeft />
            Group by
          </button>
          <hr />
          {kind === "issue"
            ? (Object.entries(ISSUE_GROUP_LABELS) as [IssueGroupKey, string][]).map(
                ([key, label]) => (
                  <button
                    key={key}
                    type="button"
                    className="item"
                    onClick={() => {
                      onChangeIssueGroup(key)
                      setSub(null)
                    }}
                  >
                    {label}
                    <span className="val">{key === issueGroup ? <Check /> : null}</span>
                  </button>
                ),
              )
            : (Object.entries(PR_GROUP_LABELS) as [PrGroupKey, string][]).map(
                ([key, label]) => (
                  <button
                    key={key}
                    type="button"
                    className="item"
                    onClick={() => {
                      onChangePrGroup(key)
                      setSub(null)
                    }}
                  >
                    {label}
                    <span className="val">{key === prGroup ? <Check /> : null}</span>
                  </button>
                ),
              )}
        </>
      ) : sub === "sort" ? (
        <>
          <button type="button" className="item gh-back" onClick={() => setSub(null)}>
            <ChevronLeft />
            Sort by
          </button>
          <hr />
          {(Object.entries(SORT_LABELS) as [SortKey, string][]).map(([key, label]) => (
            <button
              key={key}
              type="button"
              className="item"
              onClick={() => {
                onChangeSort(key)
                setSub(null)
              }}
            >
              {label}
              <span className="val">{key === sort ? <Check /> : null}</span>
            </button>
          ))}
        </>
      ) : (
        <>
          <button type="button" className="item" onClick={() => setSub("group")}>
            <Rows3 className="ico" />
            Group by
            <span className="val">
              {kind === "issue"
                ? ISSUE_GROUP_LABELS[issueGroup]
                : PR_GROUP_LABELS[prGroup]}
              <ChevronRight />
            </span>
          </button>
          <button type="button" className="item" onClick={() => setSub("sort")}>
            <ArrowDownUp className="ico" />
            Sort by
            <span className="val">
              {SORT_LABELS[sort]}
              <ChevronRight />
            </span>
          </button>
          <hr />
          <div className="ptitle">Show on rows</div>
          {kind === "issue"
            ? issueShowRows.map(([k, label]) => (
                <button
                  key={k}
                  type="button"
                  className="item"
                  role="switch"
                  aria-checked={issueShow[k]}
                  onClick={() => onToggleIssueShow(k)}
                >
                  {label}
                  <span className={`gh-toggle ${issueShow[k] ? "on" : ""}`} />
                </button>
              ))
            : prShowRows.map(([k, label]) => (
                <button
                  key={k}
                  type="button"
                  className="item"
                  role="switch"
                  aria-checked={prShow[k]}
                  onClick={() => onTogglePrShow(k)}
                >
                  {label}
                  <span className={`gh-toggle ${prShow[k] ? "on" : ""}`} />
                </button>
              ))}
        </>
      )}
    </div>
  )
}

export function StatusPopover({
  pull,
  style,
  onOpenPull,
}: {
  pull: GithubPullItem
  style: CSSProperties
  onOpenPull: (key: string) => void
}) {
  const [showAll, setShowAll] = useState(false)
  const bad = pull.checkRuns.filter((r) => r.status === "fail")
  const wait = pull.checkRuns.filter((r) => r.status === "pending")
  const ok = pull.checkRuns.filter((r) => r.status === "pass")
  const top = [...bad, ...wait]
  const summary = [
    bad.length > 0 ? `${bad.length} failing` : "",
    wait.length > 0 ? `${wait.length} running` : "",
    ok.length > 0 ? `${ok.length} passing` : "",
  ]
    .filter(Boolean)
    .join(" · ")

  return (
    <div
      className="gh-pop wide"
      role="dialog"
      aria-label="Merge status"
      style={style}
      onClick={(e) => e.stopPropagation()}
    >
      {pull.hasConflicts ? (
        <>
          <div className="ptitle cfh">
            <TriangleAlert />
            Conflicts with {pull.base}
          </div>
          <button type="button" className="item" onClick={() => onOpenPull(pull.key)}>
            Resolve conflicts
            <span className="val">
              <ArrowRight />
            </span>
          </button>
          <hr />
        </>
      ) : null}

      <div className="ptitle">Checks{summary ? ` · ${summary}` : ""}</div>
      {top.length > 0 ? (
        top.map((run, idx) => {
          const href = safeHttpsUrl(run.url ?? pull.url)
          return (
            <a
              key={`${idx}:${run.name}:${run.status}`}
              className={`gh-run ${run.status === "fail" ? "bad" : "wait"}`}
              href={href ?? undefined}
              target={href ? "_blank" : undefined}
              rel={href ? "noreferrer" : undefined}
            >
              {run.status === "fail" ? <CircleX /> : <LoaderCircle className="gh-spin" />}
              <span className="nm">
                <b>{run.name}</b>
                <span>{run.detail}</span>
              </span>
              {run.durationSeconds !== undefined ? (
                <span className="dur">{formatDuration(run.durationSeconds)}</span>
              ) : null}
              {run.status === "fail" ? <ArrowUpRight className="go" /> : null}
            </a>
          )
        })
      ) : (
        <div className={`gh-run ${pull.checks === "fail" ? "bad" : "ok"}`}>
          {pull.checks === "fail" ? <CircleX /> : <CircleCheck />}
          <span className="nm">
            <b>
              {ok.length > 0
                ? `All ${ok.length} checks passed`
                : pull.checks === "fail"
                  ? CHECKS_LABELS.fail
                  : "No failing checks"}
            </b>
          </span>
        </div>
      )}

      {showAll
        ? ok.map((run, idx) => {
            const href = safeHttpsUrl(run.url ?? pull.url)
            return (
              <a
                key={`${idx}:${run.name}:pass`}
                className="gh-run ok"
                href={href ?? undefined}
                target={href ? "_blank" : undefined}
                rel={href ? "noreferrer" : undefined}
              >
                <CircleCheck />
                <span className="nm">
                  <b>{run.name}</b>
                  <span>{run.detail}</span>
                </span>
                {run.durationSeconds !== undefined ? (
                  <span className="dur">{formatDuration(run.durationSeconds)}</span>
                ) : null}
              </a>
            )
          })
        : null}

      {ok.length > 0 ? (
        <button
          type="button"
          className="item"
          aria-expanded={showAll}
          onClick={() => setShowAll((prev) => !prev)}
        >
          {showAll
            ? "Hide passing"
            : top.length > 0
              ? `Show ${ok.length} passing`
              : "Show all checks"}
          <span className="val">{showAll ? <ChevronUp /> : <ChevronDown />}</span>
        </button>
      ) : null}
    </div>
  )
}

export function PillsPopover({
  bucketOrder,
  bucketHidden,
  style,
  onMove,
  onToggleHidden,
  onReset,
}: {
  bucketOrder: readonly Exclude<PrBucketId, "all">[]
  bucketHidden: ReadonlySet<Exclude<PrBucketId, "all">>
  style: CSSProperties
  onMove: (bucket: Exclude<PrBucketId, "all">, delta: -1 | 1) => void
  onToggleHidden: (bucket: Exclude<PrBucketId, "all">) => void
  onReset: () => void
}) {
  const byId = new Map(PR_BUCKETS.map((b) => [b.id, b]))
  return (
    <div
      className="gh-pop wide"
      role="dialog"
      aria-label="Arrange pills"
      style={style}
      onClick={(e) => e.stopPropagation()}
    >
      <div className="ptitle">Arrange pills — or drag them in the bar</div>
      {bucketOrder.map((id, index) => {
        const meta = byId.get(id)
        if (!meta) return null
        const off = bucketHidden.has(id)
        return (
          <div key={id} className={`gh-order ${off ? "off" : ""}`}>
            <span className="nm">
              {meta.dot ? <span className="d" style={{ background: meta.dot }} /> : null}
              {meta.label}
            </span>
            <button
              type="button"
              className="gh-mv"
              disabled={index === 0}
              aria-label={`Move ${meta.label} earlier`}
              onClick={() => onMove(id, -1)}
            >
              <ArrowUp />
            </button>
            <button
              type="button"
              className="gh-mv"
              disabled={index === bucketOrder.length - 1}
              aria-label={`Move ${meta.label} later`}
              onClick={() => onMove(id, 1)}
            >
              <ArrowDown />
            </button>
            <button
              type="button"
              className="gh-mv"
              aria-pressed={!off}
              aria-label={`${off ? "Show" : "Hide"} ${meta.label}`}
              onClick={() => onToggleHidden(id)}
            >
              {off ? <EyeOff /> : <Eye />}
            </button>
          </div>
        )
      })}
      <hr />
      <button
        type="button"
        className="item"
        disabled={
          bucketHidden.size === 0 &&
          bucketOrder.every((id, idx) => id === DEFAULT_BUCKET_ORDER[idx])
        }
        onClick={onReset}
      >
        <RotateCcw className="ico" />
        Reset to default
      </button>
    </div>
  )
}
