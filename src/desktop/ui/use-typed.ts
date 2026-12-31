import { useEffect, useState } from "react"

const typingMs = 180

export function useTyped(
  asked: string,
  onSettled: (typed: string) => void,
): readonly [string, (typed: string) => void] {
  const [typed, setTyped] = useState(asked)
  useEffect(() => {
    if (typed === asked) return
    const wait = setTimeout(() => onSettled(typed), typingMs)
    return () => clearTimeout(wait)
  }, [typed, asked, onSettled])
  return [typed, setTyped]
}
