import type { CSSProperties, ReactNode } from "react"
import {
  Cloud,
  Globe,
  Laptop,
  LayoutGrid,
  SlidersHorizontal,
  type LucideIcon,
} from "lucide-react"
import { DropdownMenuItem } from "@nessa-ui/react/dropdown-menu"
import { Switch } from "@nessa-ui/react/switch"
import { writeClipboardText } from "../../host"
import { DesktopIcon } from "../ui/icons"
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuTrigger,
  MenuItem,
  MenuRadioGroup,
  MenuRadioItem,
  MenuSeparator,
} from "../ui/menu"
import { UnlockSetting } from "./doc-sharing"
import { showScene } from "./driver"
import { pagesMockOn } from "./flag"
import {
  hoursLimit,
  liveApps,
  megabytesLimit,
  mockState,
  publishLimit,
  setMock,
  useMock,
  type MockState,
  type Where,
} from "./model"
import "./publish.css"

type Status = Exclude<Where, "any">

const places: Readonly<Record<Where, { name: string; icon: LucideIcon }>> = {
  any: { name: "Anywhere", icon: LayoutGrid },
  published: { name: "Published", icon: Globe },
  synced: { name: "Synced", icon: Cloud },
  here: { name: "Only on this computer", icon: Laptop },
}
const wheres = Object.keys(places) as Where[]

export function statusOf(state: MockState, artifactId: string): Status {
  if (state.published.some((each) => each.artifactId === artifactId)) return "published"
  return state.keepCopies && !state.unsynced.includes(artifactId) ? "synced" : "here"
}

export function CloudNote({ id }: { id: string }) {
  const note = useMock((state) => {
    const status = statusOf(state, id)
    if (state.where === status || status === "synced") return null
    if (status === "published") return "Published"
    return state.keepCopies ? "Only here" : null
  })
  if (!pagesMockOn || note === null) return null
  return <>{note} · </>
}

export function setSync(on: boolean) {
  setMock(on ? { dialog: "password" } : { keepCopies: false })
}

export function WhereFilter() {
  const where = useMock((state) => state.where)
  const keep = useMock((state) => state.keepCopies)
  const web = useMock((state) => state.browser !== null)
  if (!pagesMockOn) return null
  return (
    <DropdownMenu modal={false}>
      <DropdownMenuTrigger asChild>
        <button
          type="button"
          className="library-filter"
          aria-label={`Where: ${places[where].name}`}
        >
          <span>{places[where].name}</span>
          <DesktopIcon name="chevronDown" size={12} />
        </button>
      </DropdownMenuTrigger>
      <DropdownMenuContent align="end" className="library-filter-menu">
        <MenuRadioGroup
          value={where}
          onValueChange={(next) => {
            const picked = wheres.find((each) => each === next)
            if (picked) setMock({ where: picked })
          }}
        >
          {wheres.map((each) => {
            const { name, icon: Icon } = places[each]
            return (
              <MenuRadioItem key={each} value={each}>
                <Icon aria-hidden="true" />
                {name}
              </MenuRadioItem>
            )
          })}
        </MenuRadioGroup>
        {web ? null : (
          <>
            <MenuSeparator />
            <MenuItem onSelect={() => setSync(!keep)}>
              {keep ? "Turn off syncing" : "Turn on syncing…"}
            </MenuItem>
          </>
        )}
      </DropdownMenuContent>
    </DropdownMenu>
  )
}

interface CloudAction {
  readonly key: string
  readonly label: string
  readonly icon: ReactNode
  readonly run: () => void
}

export function useCloudActions(id: string): readonly CloudAction[] {
  const item = useMock((state) => state.published.find((each) => each.artifactId === id))
  const status = useMock((state) => statusOf(state, id))
  const web = useMock((state) => state.browser !== null)
  if (!pagesMockOn || web) return []
  if (item)
    return [
      {
        key: "link",
        label: "Copy link",
        icon: <DesktopIcon name="copy" size={16} aria-hidden="true" />,
        run: () => void writeClipboardText(`https://${item.address}`),
      },
      {
        key: "settings",
        label: "Page settings",
        icon: <SlidersHorizontal aria-hidden="true" />,
        run: () => setMock({ page: item.id, pageTab: "general" }),
      },
    ]
  const synced = status === "synced"
  return [
    {
      key: "sync",
      label: synced ? "Keep only on this computer" : "Sync",
      icon: synced ? <Laptop aria-hidden="true" /> : <Cloud aria-hidden="true" />,
      run: () => {
        const { keepCopies, unsynced } = mockState()
        if (synced) setMock({ unsynced: [...unsynced, id] })
        else if (keepCopies) setMock({ unsynced: unsynced.filter((each) => each !== id) })
        else setSync(true)
      },
    },
  ]
}

export function CloudItems({ id }: { id: string }) {
  return useCloudActions(id).map((each) => (
    <DropdownMenuItem key={each.key} onSelect={each.run}>
      {each.icon}
      <span>{each.label}</span>
    </DropdownMenuItem>
  ))
}

export function CloudUsage() {
  const paid = useMock((state) => state.paid)
  const published = useMock((state) => state.published.length)
  const synced = useMock((state) =>
    state.keepCopies ? 146 - 3 * state.unsynced.length : 0,
  )
  const keep = useMock((state) => state.keepCopies)
  const hours = liveApps.reduce((total, each) => total + each.hours, 0)
  return (
    <>
      <div className="pm-meters">
        <Meter
          label="Published"
          used={published}
          limit={paid ? null : publishLimit}
          onOpen={() => showScene("library-published")}
        />
        <Meter
          label="Live time"
          used={hours}
          limit={paid ? null : hoursLimit}
          unit=" hours"
        />
        <Meter
          label="Synced"
          used={synced}
          limit={paid ? null : megabytesLimit}
          unit=" MB"
          onOpen={() => showScene("library-synced")}
        />
      </div>
      <label className="pm-row">
        <span className="pm-row-text">
          <span className="pm-row-name">Sync my artifacts</span>
          <small>Encrypted, so you can read them while this computer is off.</small>
        </span>
        <Switch aria-label="Sync my artifacts" checked={keep} onCheckedChange={setSync} />
      </label>
      <UnlockSetting />
    </>
  )
}

function Meter({
  label,
  used,
  limit,
  unit = "",
  onOpen,
}: {
  label: string
  used: number
  limit: number | null
  unit?: string
  onOpen?: () => void
}) {
  const inside = (
    <>
      <span>
        {label}
        {onOpen ? <DesktopIcon name="chevronRight" size={12} /> : null}
      </span>
      <strong>
        {used}{" "}
        <small>
          {limit === null ? null : `of ${limit}`}
          {unit}
        </small>
      </strong>
      {limit === null ? null : (
        <i style={{ "--used": `${(used / limit) * 100}%` } as CSSProperties} />
      )}
    </>
  )
  return onOpen ? (
    <button type="button" className="pm-meter" onClick={onOpen}>
      {inside}
    </button>
  ) : (
    <div className="pm-meter">{inside}</div>
  )
}
