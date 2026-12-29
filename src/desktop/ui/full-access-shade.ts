import { useEffect, useState } from "react"
import type { ComposerAccess } from "./composer"

const shadeRisesMs = 1900

export function useFullAccessShade(access: ComposerAccess | undefined) {
  const [rising, setRising] = useState(false)
  useEffect(() => {
    if (!rising) return
    const settled = window.setTimeout(() => setRising(false), shadeRisesMs)
    return () => window.clearTimeout(settled)
  }, [rising])
  const full = access?.value === "full-access"
  const shown: ComposerAccess | undefined = access && {
    ...access,
    onChange: (value) => {
      setRising(value === "full-access" && !full)
      access.onChange(value)
    },
  }
  return { access: shown, rising: full && rising }
}
