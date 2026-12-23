import { useSyncExternalStore } from "react"
import {
  colorSchemeInEffect,
  parseColorSchemeChoice,
  type ColorScheme,
  type ColorSchemeChoice,
} from "../model/color-scheme"
import { storedPreference } from "./stored-preference"

const colorSchemePreference = storedPreference({
  key: "nessa.desktop.color-scheme",
  event: "nessa:desktop-color-scheme",
  parse: parseColorSchemeChoice,
})

export const useColorSchemePreference = colorSchemePreference.usePreference

const systemQuery = "(prefers-color-scheme: dark)"

function subscribe(listener: () => void) {
  const stop = colorSchemePreference.follow(listener)
  const query = typeof matchMedia === "undefined" ? undefined : matchMedia(systemQuery)
  query?.addEventListener("change", listener)
  return () => {
    stop()
    query?.removeEventListener("change", listener)
  }
}

const systemIsDark = () =>
  typeof matchMedia === "undefined" || matchMedia(systemQuery).matches

const inEffect = () =>
  colorSchemeInEffect(colorSchemePreference.current(), systemIsDark())

export function followColorScheme(
  tellHost: (choice: ColorSchemeChoice) => Promise<void> = async () => {},
): () => void {
  const show = () =>
    document.documentElement.classList.toggle("dark", inEffect() === "dark")
  let told: ColorSchemeChoice | undefined
  const tell = () => {
    const choice = colorSchemePreference.current()
    if (choice === told) return
    told = choice
    void tellHost(choice).then(show, show)
  }
  const follow = () => {
    show()
    tell()
  }
  follow()
  return subscribe(follow)
}

export function useColorSchemeInEffect(): ColorScheme {
  return useSyncExternalStore(subscribe, inEffect, () => "dark")
}
