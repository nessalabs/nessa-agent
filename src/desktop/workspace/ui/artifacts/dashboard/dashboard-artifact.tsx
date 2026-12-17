import {
  Fragment,
  useEffect,
  useMemo,
  useReducer,
  useState,
  type MutableRefObject,
  type ReactNode,
} from "react"
import { ChoiceMenu, type ChoiceOption } from "../../../../ui/choice-menu"
import {
  readDashboard,
  type Dashboard,
  type DashboardTheme,
} from "../../../model/dashboard/dashboard"
import { evaluate, type Evaluations } from "../../../model/dashboard/evaluate"
import { traceOf, type TraceTarget } from "../../../model/dashboard/trace"
import {
  nextSelection,
  shownTarget,
  traceSelection,
} from "../../../model/dashboard/trace-selection"
import { DashboardBlock } from "./dashboard-blocks"
import { DashboardSourceNote, scriptStateOf, type ScriptStates } from "./dashboard-source"
import { TracePanel } from "./trace-panel"
import { TraceProvider, Traced } from "./traced"
import "./dashboard.css"

const themeChoices: readonly ChoiceOption<DashboardTheme>[] = [
  { id: "ink", label: "Ink" },
  { id: "blue", label: "Blue" },
  { id: "color", label: "Color" },
]

function Summary({ text, evaluations }: { text: string; evaluations: Evaluations }) {
  const pieces = text.split(/(\{[A-Za-z0-9_-]+\})/)
  return (
    <p className="dashboard-summary">
      {pieces.map((piece, index): ReactNode => {
        const id = /^\{([A-Za-z0-9_-]+)\}$/.exec(piece)?.[1]
        const evaluation = id === undefined ? undefined : evaluations.get(id)
        return evaluation ? (
          <Traced
            key={index}
            target={{ metric: evaluation.metric.id }}
            label={evaluation.metric.label}
          />
        ) : (
          <Fragment key={index}>{piece}</Fragment>
        )
      })}
    </p>
  )
}

export function DashboardView({
  dashboard,
  version,
  initial,
  escapeFirst,
  railOpen = false,
  mayOpenTrace,
  editedBy,
  scriptStates,
  initialFull = false,
}: {
  dashboard: Dashboard
  version: string
  initial?: readonly TraceTarget[]
  escapeFirst?: MutableRefObject<(() => boolean) | undefined>
  railOpen?: boolean
  mayOpenTrace?: () => boolean
  editedBy?: string
  scriptStates?: ScriptStates
  initialFull?: boolean
}) {
  const evaluations = useMemo(() => evaluate(dashboard), [dashboard])
  const [picked, setTheme] = useState<DashboardTheme | undefined>(undefined)
  const theme = picked ?? dashboard.theme ?? "ink"
  const [selection, dispatch] = useReducer(nextSelection, version, (start) => ({
    ...traceSelection(start),
    shown: initial ?? [],
    full: initialFull && (initial ?? []).length > 0,
  }))
  useEffect(() => {
    dispatch({
      kind: "replaced",
      version,
      exists: (target) => traceOf(evaluations, target) !== undefined,
    })
  }, [version, evaluations])
  const [railWas, setRailWas] = useState(railOpen)
  if (railWas !== railOpen) {
    setRailWas(railOpen)
    if (railOpen) dispatch({ kind: "close" })
  }
  const shown = shownTarget(selection)
  const full = selection.full
  const trace = shown ? traceOf(evaluations, shown) : undefined
  useEffect(() => {
    if (!escapeFirst) return
    escapeFirst.current = () => {
      if (!shown) return false
      dispatch({ kind: full ? "restore" : "close" })
      return true
    }
    return () => {
      escapeFirst.current = undefined
    }
  }, [escapeFirst, shown, full])
  const reach = useMemo(
    () => ({
      evaluations,
      shown: trace ? shown : undefined,
      open: (target: TraceTarget) => {
        if (mayOpenTrace && !mayOpenTrace()) return
        dispatch({ kind: "open", target })
      },
      drill: (target: TraceTarget) => {
        if (mayOpenTrace && !mayOpenTrace()) return
        dispatch({ kind: "drill", target })
      },
    }),
    [evaluations, shown, trace, mayOpenTrace],
  )
  return (
    <TraceProvider value={reach}>
      <div
        className="dashboard"
        data-dashboard=""
        data-trace-open={trace ? "" : undefined}
        data-trace-full={trace && selection.full ? "" : undefined}
        data-dashboard-theme={theme}
        onKeyDownCapture={(event) => {
          event.currentTarget.dataset.input = "keys"
        }}
        onPointerDownCapture={(event) => {
          event.currentTarget.dataset.input = "pointer"
        }}
      >
        <div className="dashboard-main" inert={trace !== undefined && selection.full}>
          <div className="dashboard-scroll">
            <div className="dashboard-page">
              <div className="dashboard-head">
                <h2 className="dashboard-title">{dashboard.title}</h2>
                <ChoiceMenu
                  tone="quiet"
                  label="Theme"
                  value={theme}
                  options={themeChoices}
                  onChange={setTheme}
                  data-dashboard-theme-choice=""
                />
              </div>
              {dashboard.summary ? (
                <Summary text={dashboard.summary} evaluations={evaluations} />
              ) : null}
              {dashboard.blocks.map((block, index) => (
                <DashboardBlock key={index} block={block} />
              ))}
              <DashboardSourceNote
                sources={dashboard.sources}
                states={scriptStates}
                editedBy={editedBy}
              />
            </div>
          </div>
        </div>
        {trace ? (
          <TracePanel
            key={`${trace.target.metric}:${trace.target.part ?? ""}`}
            trace={trace}
            canGoBack={selection.shown.length > 1}
            full={selection.full}
            scriptState={scriptStateOf(scriptStates, trace.source.id)}
            onSize={() => dispatch({ kind: selection.full ? "restore" : "maximize" })}
            onBack={() => dispatch({ kind: "back" })}
            onClose={() => dispatch({ kind: "close" })}
            onFollow={(target) => dispatch({ kind: "follow", target })}
          />
        ) : null}
      </div>
    </TraceProvider>
  )
}

export function DashboardArtifact({
  text,
  version,
  escapeFirst,
  railOpen,
  mayOpenTrace,
  editedBy,
}: {
  text: string
  version: string
  escapeFirst?: MutableRefObject<(() => boolean) | undefined>
  railOpen?: boolean
  mayOpenTrace?: () => boolean
  editedBy?: string
}) {
  const read = useMemo(() => readDashboard(text), [text])
  if (read.kind === "unreadable")
    return (
      <div className="dashboard-unreadable">
        <p>This dashboard cannot be shown.</p>
        <p className="dashboard-trace-muted">{read.problem}</p>
      </div>
    )
  return (
    <DashboardView
      dashboard={read.dashboard}
      version={version}
      escapeFirst={escapeFirst}
      railOpen={railOpen}
      mayOpenTrace={mayOpenTrace}
      editedBy={editedBy}
    />
  )
}
