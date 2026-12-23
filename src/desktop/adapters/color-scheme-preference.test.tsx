// @vitest-environment jsdom
import { act } from "react"
import { createRoot } from "react-dom/client"
import { afterEach, beforeEach, expect, it, vi } from "vitest"
import {
  followColorScheme,
  useColorSchemeInEffect,
  useColorSchemePreference,
} from "./color-scheme-preference"

const key = "nessa.desktop.color-scheme"
const isDark = () => document.documentElement.classList.contains("dark")

let systemDark = true
const systemListeners = new Set<() => void>()
const system = (dark: boolean) => {
  systemDark = dark
  for (const listener of systemListeners) listener()
}
const stops: (() => void)[] = []
const follow = (tellHost?: Parameters<typeof followColorScheme>[0]) => {
  const stop = followColorScheme(tellHost)
  stops.push(stop)
  return stop
}
const elsewhere = (choice: string) => {
  localStorage.setItem(key, choice)
  dispatchEvent(new StorageEvent("storage", { key, newValue: choice }))
}

beforeEach(() => {
  systemDark = true
  localStorage.clear()
  vi.stubGlobal("matchMedia", () => ({
    get matches() {
      return systemDark
    },
    addEventListener: (_: string, listener: () => void) => systemListeners.add(listener),
    removeEventListener: (_: string, listener: () => void) =>
      systemListeners.delete(listener),
  }))
})

afterEach(() => {
  for (const stop of stops.splice(0)) stop()
  vi.unstubAllGlobals()
  localStorage.clear()
})

it("[SCHEME-001|test|dark-until-chosen] is dark until a person chooses", () => {
  systemDark = false
  follow()
  expect(isDark()).toBe(true)
})

it("[SCHEME-001|test|follows-the-system] follows the system only while told to match it", () => {
  localStorage.setItem(key, "system")
  follow()
  system(false)
  expect(isDark()).toBe(false)
  system(true)
  expect(isDark()).toBe(true)
  elsewhere("dark")
  system(false)
  expect(isDark()).toBe(true)
})

it("[SCHEME-002|test|another-window-changes-it] changes when another window's choice arrives, and tells the host each choice once", async () => {
  const told: string[] = []
  follow(async (choice) => {
    told.push(choice)
  })
  elsewhere("light")
  expect(isDark()).toBe(false)
  elsewhere("light")
  await Promise.resolve()
  expect(told).toEqual(["dark", "light"])
})

it("[SCHEME-002|test|host-refuses] keeps the page's choice when the host refuses it", async () => {
  localStorage.setItem(key, "light")
  follow(() => Promise.reject(new Error("no window")))
  await Promise.resolve()
  expect(isDark()).toBe(false)
})

it("stops following once stopped", () => {
  const stop = follow()
  stop()
  elsewhere("light")
  expect(isDark()).toBe(true)
  expect(systemListeners.size).toBe(0)
})

it("tells every reader in the window the scheme in effect", async () => {
  const host = document.createElement("div")
  const root = createRoot(host)
  let choose: (choice: "light") => void = () => {}
  function Reader() {
    const [, set] = useColorSchemePreference()
    choose = set
    return useColorSchemeInEffect()
  }
  await act(async () => root.render(<Reader />))
  expect(host.textContent).toBe("dark")
  await act(async () => choose("light"))
  expect(host.textContent).toBe("light")
  await act(async () => root.unmount())
})
