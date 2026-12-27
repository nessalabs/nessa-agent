import { useCallback, useEffect, useRef } from "react"
import type { SimulatorsSource } from "../application/ports"
import { withInput, type PhoneInput } from "../model/phone-inputs"
import { troubleOf } from "../model/words"

export function useInputs({
  source,
  phoneId,
  onTrouble,
  onWorked,
}: {
  source: SimulatorsSource
  phoneId: string
  onTrouble: (words: string) => void
  onWorked: () => void
}): (input: PhoneInput) => void {
  const waiting = useRef<readonly PhoneInput[]>([])
  const isSending = useRef(false)
  const told = useRef({ onTrouble, onWorked })
  told.current = { onTrouble, onWorked }
  useEffect(
    () => () => {
      waiting.current = []
    },
    [],
  )
  const send = useCallback(async () => {
    if (isSending.current) return
    isSending.current = true
    try {
      for (let next = waiting.current[0]; next; next = waiting.current[0]) {
        waiting.current = waiting.current.slice(1)
        const answer = await source.input(phoneId, next)
        if (answer.ok) told.current.onWorked()
        else {
          waiting.current = []
          told.current.onTrouble(troubleOf("input", answer))
        }
      }
    } finally {
      isSending.current = false
    }
  }, [source, phoneId])
  return useCallback(
    (input) => {
      waiting.current = withInput(waiting.current, input)
      void send()
    },
    [send],
  )
}
