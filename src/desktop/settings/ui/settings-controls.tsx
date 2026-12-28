import {
  Children,
  Fragment,
  createContext,
  isValidElement,
  useContext,
  useId,
  useLayoutEffect,
  useRef,
  type KeyboardEventHandler,
  type ReactNode,
} from "react"
import { createPortal } from "react-dom"
import { useControlLabel } from "@nessa-ui/react/lib/control-label"
import {
  SegmentedControl,
  SegmentedControlOption,
} from "@nessa-ui/react/segmented-control"
import { SettingsGroup, SettingsRow } from "@nessa-ui/react/settings-group"
import { Switch } from "@nessa-ui/react/switch"
import {
  namesItsTab,
  setting,
  type GateOpen,
  type SettingId,
  type SettingsTabId,
} from "../model/settings-catalogue"
import { useWorkspaceLayoutPreference } from "../../adapters/workspace-layout-preference"
import { type WorkspaceLayoutId, workspaceLayouts } from "../../model/workspace-layout"
import { tooltip } from "../../ui/tooltip"
import { IconButton } from "../../ui/icon-button"
import { ChoiceMenu, type ChoiceOption } from "../../ui/choice-menu"
import type { DesktopIconRole } from "../../ui/icons"
import "./item-row.css"

export const FoundSetting = createContext<SettingId | null>(null)

export const SettingsGroupSurface = createContext<"card" | "flat">("flat")

export const SettingsGateOpen = createContext<GateOpen>(() => true)

export const SettingsOpenTab = createContext<(tab: SettingsTabId) => void>(() => {})

export const settingsHeadingId = "settings-heading"

export const SettingsOwnHeader = createContext<(owned: boolean) => void>(() => {})

export const SettingsPageChosen = createContext(0)

export const SettingsHeaderPlace = createContext<HTMLElement | null>(null)

export function SettingsHeaderAction({ children }: { children: ReactNode }) {
  const place = useContext(SettingsHeaderPlace)
  return place ? createPortal(children, place) : null
}

export function useOwnHeader(owned: boolean) {
  const own = useContext(SettingsOwnHeader)
  useLayoutEffect(() => {
    if (!owned) return
    own(true)
    return () => own(false)
  }, [own, owned])
}

const RowDescription = createContext<string | undefined>(undefined)

const RowAvailable = createContext(true)

const GroupNote = createContext<string | undefined>(undefined)

const notYet = "Not available yet"

function describedBy(...ids: (string | undefined)[]): string | undefined {
  const present = [...new Set(ids.filter(Boolean))]
  return present.length > 0 ? present.join(" ") : undefined
}

function footnoteOf(noteId: string | undefined, note: ReactNode): ReactNode {
  if (!noteId && !note) return undefined
  return (
    <>
      {noteId ? (
        <span id={noteId} className="settings-unavailable">
          {notYet}
        </span>
      ) : null}
      {noteId && note ? " · " : null}
      {note}
    </>
  )
}

export function Group({
  title,
  note,
  leading,
  even,
  children,
}: {
  title?: string
  note?: ReactNode
  leading?: boolean
  even?: boolean
  children: ReactNode
}) {
  const surface = useContext(SettingsGroupSurface)
  return (
    <SettingsGroup
      surface={surface}
      className={[
        "settings-group",
        leading && "settings-group-leading",
        even && "settings-group-even",
      ]
        .filter(Boolean)
        .join(" ")}
      title={title}
      footnote={note}
    >
      {children}
    </SettingsGroup>
  )
}

function appliesIn(layouts: readonly WorkspaceLayoutId[]): string {
  const label = (id: WorkspaceLayoutId) =>
    workspaceLayouts.find((each) => each.id === id)?.label ?? id
  return `${layouts.map(label).join(" or ")} only`
}

export function Row({ id, children }: { id: SettingId; children?: ReactNode }) {
  const entry = setting(id)
  const found = useContext(FoundSetting) === id
  const [layout] = useWorkspaceLayoutPreference()
  const elsewhere =
    entry.layouts !== undefined && !entry.layouts.includes(layout)
      ? appliesIn(entry.layouts)
      : undefined
  return (
    <ItemRow
      label={entry.label}
      detail={elsewhere ?? entry.detail}
      setting={id}
      found={found}
      unavailable={elsewhere !== undefined}
      control={children}
    />
  )
}

function hasRenderableChild(children: ReactNode): boolean {
  return Children.toArray(children).some((child) => {
    if (typeof child === "string") return child.trim() !== ""
    if (isValidElement<{ children?: ReactNode }>(child) && child.type === Fragment) {
      return hasRenderableChild(child.props.children)
    }
    return true
  })
}

export function ItemRow({
  label,
  detail,
  leading,
  control,
  children,
  setting: settingId,
  found,
  unavailable,
  describedBy: also,
  className,
  onKeyDown,
  ...data
}: {
  label: ReactNode
  detail?: ReactNode
  leading?: ReactNode
  control?: ReactNode
  children?: ReactNode
  setting?: SettingId
  found?: boolean
  unavailable?: boolean
  describedBy?: string
  className?: string
  onKeyDown?: KeyboardEventHandler<HTMLDivElement>
} & { [data: `data-${string}`]: string | boolean | undefined }) {
  const detailId = useId()
  const inherited = useContext(RowDescription)
  const inGroup = useContext(RowAvailable)
  const available = inGroup && unavailable !== true
  const hasContent = hasRenderableChild(children)
  return (
    <RowAvailable.Provider value={available}>
      <RowDescription.Provider
        value={describedBy(inherited, detail ? detailId : undefined, also)}
      >
        <SettingsRow
          {...data}
          onKeyDown={onKeyDown}
          className={className ? `settings-row ${className}` : "settings-row"}
          data-setting={settingId ?? data["data-setting"]}
          found={found}
          label={label}
          detail={detail ? <span id={detailId}>{detail}</span> : undefined}
          leading={
            leading ? <span className="settings-row-leading">{leading}</span> : undefined
          }
          control={control ?? undefined}
          disabled={!available}
        >
          {hasContent ? children : undefined}
        </SettingsRow>
      </RowDescription.Provider>
    </RowAvailable.Provider>
  )
}

export function SettingGroup({
  id,
  note,
  pending,
  children,
}: {
  id: SettingId
  note?: string
  pending?: boolean
  children: ReactNode
}) {
  const surface = useContext(SettingsGroupSurface)
  const found = useContext(FoundSetting) === id
  const nameId = useId()
  const noteId = useId()
  const entry = setting(id)
  const available = pending !== true
  return (
    <SettingsGroup
      surface={surface}
      className="settings-group"
      data-setting={id}
      data-found={found || undefined}
      data-pending={!available || undefined}
      data-title={namesItsTab(id) ? "hidden" : undefined}
      title={<span id={nameId}>{entry.label}</span>}
      footnote={footnoteOf(available ? undefined : noteId, note)}
    >
      <RowAvailable.Provider value={available}>
        <GroupNote.Provider value={available ? undefined : noteId}>
          <RowDescription.Provider value={available ? undefined : noteId}>
            {children}
          </RowDescription.Provider>
        </GroupNote.Provider>
      </RowAvailable.Provider>
    </SettingsGroup>
  )
}

const onOrOff = [
  { id: "on", label: "On" },
  { id: "off", label: "Off" },
] as const
export function Toggle({
  checked,
  onChange,
  label,
  menuLabel,
  disabled,
  busy,
  "aria-labelledby": labelledBy,
}: {
  checked: boolean | "mixed"
  onChange: (next: boolean) => void
  menuLabel?: string
  label?: string
  disabled?: boolean
  busy?: boolean
  "aria-labelledby"?: string
}) {
  const description = useContext(RowDescription)
  const available = useContext(RowAvailable)
  const place = useRef<HTMLSpanElement>(null)
  const focused = useRef(false)
  const mixed = checked === "mixed"
  const change = (next: boolean) => {
    if (!busy) onChange(next)
  }
  useLayoutEffect(() => {
    if (focused.current) place.current?.querySelector("button")?.focus()
  }, [mixed])
  return (
    <span
      ref={place}
      className="settings-toggle"
      onFocus={() => {
        focused.current = true
      }}
      onBlur={() => {
        focused.current = false
      }}
    >
      {mixed ? (
        <ChoiceMenu
          value={undefined}
          options={onOrOff}
          label={menuLabel ?? label ?? "Setting"}
          placeholder="Mixed"
          disabled={!available || disabled === true}
          describedBy={description}
          onChange={(next) => change(next === "on")}
        />
      ) : (
        <Switch
          className="settings-switch"
          checked={checked}
          onCheckedChange={change}
          disabled={!available || disabled === true}
          aria-disabled={busy || undefined}
          aria-label={label}
          aria-labelledby={label ? undefined : labelledBy}
          aria-describedby={label ? undefined : description}
        />
      )}
    </span>
  )
}

export function Segmented<T extends string>({
  value,
  options,
  onChange,
  art,
  label,
  "aria-labelledby": labelledBy,
}: {
  value: T
  options: readonly { id: T; label: string; disabled?: boolean }[]
  onChange: (next: T) => void
  art?: (id: T) => ReactNode
  label?: string
  "aria-labelledby"?: string
}) {
  const name = useControlLabel({ "aria-label": label, "aria-labelledby": labelledBy })
  const description = useContext(RowDescription)
  const available = useContext(RowAvailable)
  return (
    <SegmentedControl
      variant="glass"
      className="settings-segmented"
      value={value}
      onValueChange={(next) => {
        const option = options.find((each) => each.id === next)
        if (option && !option.disabled) onChange(option.id)
      }}
      {...name}
      aria-describedby={description}
    >
      {options.map((option) => (
        <SegmentedControlOption
          key={option.id}
          value={option.id}
          data-value={option.id}
          disabled={!available || option.disabled === true}
          {...(art ? { "aria-label": option.label, ...tooltip(option.label) } : {})}
        >
          {art ? art(option.id) : option.label}
        </SegmentedControlOption>
      ))}
    </SegmentedControl>
  )
}

export function Choice<T extends string>({
  label,
  disabled,
  ...props
}: {
  value: T | undefined
  options: readonly ChoiceOption<T>[]
  onChange: (next: T) => void
  label: string
  disabled?: boolean
  placeholder?: string
  busy?: boolean
} & { [data: `data-${string}`]: string | boolean | undefined }) {
  const description = useContext(RowDescription)
  const available = useContext(RowAvailable)
  return (
    <ChoiceMenu
      {...props}
      label={label}
      disabled={!available || disabled}
      describedBy={description}
    />
  )
}

export function PendingAction({ children }: { children: ReactNode }) {
  const description = useContext(RowDescription)
  return (
    <button
      type="button"
      className="settings-button"
      disabled
      aria-describedby={description}
      {...tooltip(notYet)}
    >
      {children}
    </button>
  )
}

export function RowAction({
  children,
  onClick,
  disabled,
  icon,
  ...data
}: {
  children: ReactNode
  onClick: () => void
  disabled?: boolean
  icon?: DesktopIconRole
  "aria-label"?: string
  "aria-describedby"?: string
  "aria-disabled"?: boolean
  "aria-expanded"?: boolean
  "aria-controls"?: string
} & { [data: `data-${string}`]: string | undefined }) {
  const description = useContext(RowDescription)
  const available = useContext(RowAvailable)
  if (icon && typeof children === "string")
    return (
      <IconButton
        icon={icon}
        label={children}
        disabled={!available || disabled === true}
        aria-describedby={description}
        onClick={onClick}
        {...data}
      />
    )
  return (
    <button
      type="button"
      className="settings-button"
      disabled={!available || disabled === true}
      aria-describedby={description}
      onClick={onClick}
      {...data}
    >
      {children}
    </button>
  )
}

export function RowLink({
  children,
  href,
  ...data
}: {
  children: ReactNode
  href: string
} & { readonly [attribute: `data-${string}`]: string | boolean | undefined }) {
  const description = useContext(RowDescription)
  return (
    <a
      className="settings-button settings-button-link"
      href={href}
      aria-describedby={description}
      {...data}
    >
      {children}
    </a>
  )
}

export function SettingsKeys({
  children,
  held,
}: {
  children: ReactNode
  held?: boolean
}) {
  return (
    <kbd className="settings-kbd" data-held={held || undefined}>
      {children}
    </kbd>
  )
}
