import {
  useContext,
  useEffect,
  useLayoutEffect,
  useRef,
  useState,
  type ReactNode,
} from "react"
import { UsageMeter } from "@nessa-ui/react/usage-meter"
import {
  ErrorCode,
  refusalOf,
  useCloudSources,
  useHeld,
  type CloudUsage,
  type CopiesChange,
  type CopiesStanding,
} from "../../cloud"
import { AccountKeyStep } from "../../account-key/ui/account-key-step"
import { openLibrary, type LibraryOpening } from "../../library"
import { ReadFailure, type Shown } from "../../teams"
import { useVaultUnlock } from "../../../vault"
import {
  accountCloudView,
  accountRefused,
  type AccountCloudView,
  type Heard,
  type SyncView,
  type UsageView,
} from "../model/account-cloud"
import { usageFigures, usageLabels, type UsageFigureId } from "../model/cloud-usage"
import { ItemRow, RowAction, Toggle } from "./settings-controls"
import { GlyphMark } from "./service-mark"
import { LeaveSettings } from "./settings-wiring"
import "./cloud-usage.css"

export interface AccountCloud extends AccountCloudView {
  readonly readAgain: () => void
  readonly changeAgain: () => void
  readonly turnSync: (on: boolean) => void
}

export function useAccountCloud(
  signedIn: { readonly accountId: string; readonly times: number } | undefined,
  onAccountRefused: () => void,
): AccountCloud {
  const { usage, copies } = useCloudSources()
  const ensure = useVaultUnlock()
  const [opening, setOpening] = useState(false)
  const [asked, setAsked] = useState<readonly unknown[]>([])
  const accountId = signedIn?.accountId
  const key = signedIn ? `${signedIn.accountId} ${signedIn.times}` : ""
  const connected = accountId !== undefined
  const { read } = useHeld<CloudUsage | null>(key, {
    read: async () => (connected && usage ? usage.usage(accountId) : null),
    ...(usage ? { follow: (changed) => usage.follow(changed) } : {}),
  })
  const outdated = useRef<() => boolean>(() => false)
  const sync = useHeld<CopiesStanding | null, CopiesChange>(key, {
    read: async () => (connected && copies ? copies.standing() : null),
    ...(copies
      ? {
          change: (id, next) => copies.change(id, next),
          follow: (changed) =>
            copies.follow(() => {
              if (!outdated.current()) changed()
            }),
        }
      : {}),
  })
  const { change } = sync
  outdated.current = () => {
    if (change.kind !== "refused") return false
    sync.dismiss()
    return true
  }

  const usageError = failedRead(read)?.error
  const syncError = failedRead(sync.read)?.error
  useEffect(() => {
    if ([usageError, syncError].some((each) => each && accountRefused(refusalOf(each))))
      onAccountRefused()
  }, [usageError, syncError, onAccountRefused])

  const afterUnlock = async (then: () => void) => {
    setOpening(true)
    try {
      if (await ensure()) then()
    } finally {
      setOpening(false)
    }
  }
  const askBoth = () => {
    setAsked([usageError, syncError])
    failedRead(read)?.retry()
    if (!outdated.current()) failedRead(sync.read)?.retry()
  }
  const locked = [usageError, syncError].some(
    (each) => each !== undefined && refusalOf(each).kind === "locked",
  )
  return {
    ...accountCloudView({
      usage: connected && usage ? heard(read, asked) : undefined,
      standing: connected && copies ? heard(sync.read, asked) : undefined,
      change,
      opening,
    }),
    readAgain: () => (locked ? void afterUnlock(askBoth) : askBoth()),
    changeAgain: () =>
      void afterUnlock(() => {
        setAsked([usageError, syncError])
        failedRead(read)?.retry()
        sync.retry()
      }),
    turnSync: (on) => void afterUnlock(() => sync.send({ kind: "keep_all", on })),
  }
}

function failedRead(read: Shown<unknown>) {
  if (read.kind === "failed") return read
  return read.kind === "read" ? read.stale : undefined
}

function heard<T>(read: Shown<T | null>, asked: readonly unknown[]): Heard<T> {
  const failed = failedRead(read)
  return {
    value: read.kind === "read" ? (read.value ?? undefined) : undefined,
    refusal: failed && refusalOf(failed.error),
    asking: failed !== undefined && asked.includes(failed.error),
  }
}

const waiting: readonly UsageFigureId[] = ["published", "live", "stored"]
const blank = () => "\u00a0"

export function CloudUsageMeters({
  view: { usage, reading, line, runId, signIn },
  readAgain,
  signInAgain,
}: {
  view: UsageView
  readAgain: () => void
  signInAgain: () => void
}) {
  const leave = useContext(LeaveSettings)
  const { publish, copies } = useCloudSources()
  const show = (where: LibraryOpening["where"]) => () => {
    leave()
    openLibrary({ where })
  }
  const opens: Readonly<Partial<Record<UsageFigureId, () => void>>> = {
    ...(publish ? { published: show("published") } : {}),
    ...(copies ? { stored: show("synced") } : {}),
  }
  return (
    <KeepsFocus
      className="cloud-usage-place"
      shows={line ? "again" : "figures"}
      control={line !== undefined}
    >
      {usage || reading ? (
        <div
          className="cloud-usage"
          data-cloud-usage={usage ? "read" : "reading"}
          aria-busy={usage ? undefined : true}
        >
          {usage
            ? usageFigures(usage).map((each) => drawFigure(each, opens[each.id]))
            : waiting.map(drawPlace)}
        </div>
      ) : null}
      {line ? (
        <div className="cloud-usage-unread">
          <ReadFailure
            flush
            text={line}
            retry={signIn ? signInAgain : readAgain}
            action={signIn ? "Sign in…" : "Try again"}
          />
          <ErrorCode runId={runId} />
        </div>
      ) : null}
    </KeepsFocus>
  )
}

function drawFigure(
  figure: ReturnType<typeof usageFigures>[number],
  onOpen: (() => void) | undefined,
) {
  const { id, label, used, limit, usedText, limitText, unit, full } = figure
  return (
    <UsageMeter
      key={id}
      data-usage-figure={id}
      label={label}
      used={used}
      limit={limit}
      formatValue={() => usedText}
      formatLimit={() => `of ${limitText}`}
      {...(unit ? { unit } : {})}
      {...(full ? { tone: "bad" as const } : {})}
      {...(onOpen ? { onOpen } : {})}
    />
  )
}

function drawPlace(id: UsageFigureId) {
  return (
    <UsageMeter
      key={id}
      aria-hidden="true"
      label={usageLabels[id]}
      used={0}
      limit={1}
      formatValue={blank}
      formatLimit={blank}
    />
  )
}

export function CloudSyncRow({
  view: { text, runId, again, on, resting },
  account: { readAgain, changeAgain, turnSync },
  userId,
}: {
  view: SyncView
  account: AccountCloud
  userId: string
}) {
  const [making, setMaking] = useState(false)
  const turn = (on: boolean) => (on ? setMaking(true) : turnSync(on))
  return (
    <>
      <ItemRow
        data-setting="cloud-sync"
        leading={<GlyphMark icon="refresh" />}
        label="Sync my artifacts"
        detail={
          <>
            <span role="status">
              {text ?? "Encrypted, so you can read them while this computer is off."}
            </span>
            <ErrorCode runId={runId} />
          </>
        }
        control={
          <KeepsFocus
            className="cloud-sync-control"
            shows={again ?? (on === undefined ? "nothing" : "switch")}
            control
          >
            {again ? (
              <RowAction onClick={again === "change" ? changeAgain : readAgain}>
                Try again
              </RowAction>
            ) : on === undefined ? null : (
              <Toggle checked={on} busy={resting || making} onChange={turn} />
            )}
          </KeepsFocus>
        }
      />
      {making ? (
        <AccountKeyStep
          account={userId}
          onEnd={(end) => {
            setMaking(false)
            if (end.kind === "ready") turnSync(true)
          }}
        />
      ) : null}
    </>
  )
}

function KeepsFocus({
  shows,
  control,
  className,
  children,
}: {
  shows: string
  control: boolean
  className: string
  children: ReactNode
}) {
  const place = useRef<HTMLDivElement>(null)
  const held = useRef(false)
  useLayoutEffect(() => {
    const at = document.activeElement
    if (!held.current || (at !== null && at !== document.body && at !== place.current))
      return
    const next = (control && place.current?.querySelector("button")) || place.current
    next?.focus()
  }, [shows, control])
  return (
    <div
      ref={place}
      className={className}
      tabIndex={-1}
      onFocus={() => (held.current = true)}
      onBlur={() => (held.current = false)}
    >
      {children}
    </div>
  )
}
