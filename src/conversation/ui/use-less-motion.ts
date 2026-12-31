import { useSyncExternalStore } from "react"

const ASKED = "(prefers-reduced-motion: reduce)"

const follow = (changed: () => void) => {
  const system = window.matchMedia(ASKED)
  const chosen = new MutationObserver(changed)
  system.addEventListener("change", changed)
  chosen.observe(document.documentElement, { attributeFilter: ["data-motion"] })
  return () => {
    system.removeEventListener("change", changed)
    chosen.disconnect()
  }
}

const isLess = () => {
  const { motion } = document.documentElement.dataset
  return motion === undefined ? window.matchMedia(ASKED).matches : motion === "reduced"
}

export const useLessMotion = (): boolean => useSyncExternalStore(follow, isLess)
