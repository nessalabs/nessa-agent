import { createContext, useContext, useEffect, useRef } from "react"
import { X } from "lucide-react"
import {
  settingsCategories,
  type SettingsCategoryId,
} from "../settings/model/settings-catalogue"
import { pagesMockOn } from "./flag"
import { mockState, setMock, useMock, type Environment } from "./model"
import { Pick } from "./publish-dialog"

const names: Readonly<Record<Environment, string>> = {
  all: "All environments",
  mac: "This Mac",
  box: "Cloud box",
}

export const SettingHere = createContext<string | undefined>(undefined)

export function useHere(checked: boolean, onChange: (next: boolean) => void) {
  const id = useContext(SettingHere)
  const environment = useMock((state) => state.environment)
  const only = useMock((state) => state.onlyHere)
  const key = `${environment}:${id}`
  if (!pagesMockOn || id === undefined || environment === "all")
    return { checked, onChange }
  return {
    checked: Object.hasOwn(only, key) ? only[key] === true : checked,
    onChange: (next: boolean) => {
      const rest = Object.fromEntries(
        Object.entries(mockState().onlyHere).filter(([each]) => each !== key),
      )
      setMock({ onlyHere: next === checked ? rest : { ...rest, [key]: next } })
    },
  }
}

export function useHereNote(id: string) {
  const environment = useMock((state) => state.environment)
  const only = useMock((state) => state.onlyHere)
  if (!pagesMockOn) return undefined
  if (environment !== "all")
    return Object.hasOwn(only, `${environment}:${id}`)
      ? `Only on ${names[environment]}`
      : undefined
  const changed = (["mac", "box"] as const).filter((each) =>
    Object.hasOwn(only, `${each}:${id}`),
  )
  return changed.length > 0
    ? `Different on ${changed.map((each) => names[each]).join(" and ")}`
    : undefined
}

export function EnvironmentPicker({
  sidebarOpen,
  toggleSidebar,
  onClose,
  chooseCategory,
}: {
  chooseCategory: (id: SettingsCategoryId) => void
  sidebarOpen: boolean
  toggleSidebar: () => void
  onClose: () => void
}) {
  const environment = useMock((state) => state.environment)
  const scene = useMock((state) => state.scene)
  const bare = useMock((state) => state.bareSettings)
  const settle = useRef(() => {})
  settle.current = () => {
    const open = !bare && window.innerWidth > 760
    if (open !== sidebarOpen) toggleSidebar()
    const page = mockState().settingsPage
    const found = settingsCategories.find((each) => each.id === page)
    if (found) chooseCategory(found.id)
  }
  useEffect(() => settle.current(), [scene])
  return (
    <>
      <span className="pm-environment">
        <Pick
          value={environment}
          names={names}
          label="Environment"
          onPick={(next) => setMock({ environment: next })}
        />
      </span>
      {sidebarOpen ? null : (
        <button
          type="button"
          className="settings-titlebar-button pm-settings-close"
          aria-label="Close Settings"
          onClick={onClose}
        >
          <X aria-hidden="true" />
        </button>
      )}
    </>
  )
}
