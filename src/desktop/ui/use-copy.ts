import { useCallback, useEffect, useState } from "react"
import { useClipboardWrite } from "../../conversation"

export type CopySaid = "copied" | "refused" | undefined

const saidFor = 1400

export function useCopy(
  text: string,
): { readonly said: CopySaid; readonly copy: () => void } | null {
  const write = useClipboardWrite()
  const [said, setSaid] = useState<CopySaid>()
  useEffect(() => {
    if (!said) return
    const timer = setTimeout(() => setSaid(undefined), saidFor)
    return () => clearTimeout(timer)
  }, [said])
  const copy = useCallback(() => {
    if (!write) return
    void write(text).then(
      () => setSaid("copied"),
      () => setSaid("refused"),
    )
  }, [write, text])
  return write ? { said, copy } : null
}

export const copyIcon = (said: CopySaid) =>
  said === "copied" ? "check" : said === "refused" ? "close" : "copy"
