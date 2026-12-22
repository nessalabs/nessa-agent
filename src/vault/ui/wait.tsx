import { useEffect, useState } from "react"

export function useSecondsLeft(seconds: number, read: object): number {
  const [left, setLeft] = useState({ read, seconds })
  if (left.read !== read) setLeft({ read, seconds })
  const counting = left.seconds > 0
  useEffect(() => {
    if (!counting) return
    const timer = window.setInterval(
      () => setLeft((now) => ({ ...now, seconds: Math.max(0, now.seconds - 1) })),
      1_000,
    )
    return () => window.clearInterval(timer)
  }, [counting, read])
  return left.read === read ? left.seconds : seconds
}

export function waitLabel(seconds: number): string {
  if (seconds < 60) return `${seconds} s`
  return `${Math.floor(seconds / 60)}:${String(seconds % 60).padStart(2, "0")} min`
}
