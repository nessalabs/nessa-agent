import { useEffect, useState } from "react"

export function useKeptApps(
  active: string | undefined,
  allowed: readonly string[] | undefined,
): readonly string[] {
  const [kept, setKept] = useState<readonly string[]>([])
  const names = allowed && JSON.stringify(allowed)

  useEffect(() => {
    if (!active) return
    setKept((prev) => (prev.includes(active) ? prev : [...prev, active]))
  }, [active])

  useEffect(() => {
    if (names === undefined) return
    const still = new Set(JSON.parse(names) as string[])
    setKept((prev) => {
      const next = prev.filter((id) => still.has(id))
      return next.length === prev.length ? prev : next
    })
  }, [names])

  return active && !kept.includes(active) ? [...kept, active] : kept
}
