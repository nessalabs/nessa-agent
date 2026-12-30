import { useCallback, useEffect, useRef } from "react"
import type { SimulatorsSource } from "../application/ports"
import {
  isRoomFor,
  mostPasted,
  pastedPieces,
  provesTouch,
  withInput,
  type PhoneInput,
} from "../model/phone-inputs"
import type { Trouble } from "../model/phone-session"
import { troubleOf } from "../model/words"

export function useInputs({
  source,
  phoneId,
  onTrouble,
  onWorked,
}: {
  source: SimulatorsSource
  phoneId: string
  onTrouble: (trouble: Trouble) => void
  onWorked: (isTouchOn: boolean) => void
}) {
  const waiting = useRef<readonly PhoneInput[]>([])
  const isSending = useRef(false)
  const told = useRef({ onTrouble, onWorked })
  told.current = { onTrouble, onWorked }
  const isOver = useRef(false)
  const newestTouch = useRef<string>(undefined)
  const refusedTouch = useRef<string>(undefined)
  useEffect(() => {
    isOver.current = false
    return () => {
      isOver.current = true
      waiting.current = []
    }
  }, [])
  const send = useCallback(async () => {
    if (isSending.current) return
    isSending.current = true
    try {
      for (let next = waiting.current[0]; next; next = waiting.current[0]) {
        waiting.current = waiting.current.slice(1)
        const answer = await source.input(phoneId, next)
        if (isOver.current) return
        if (answer.ok) told.current.onWorked(provesTouch(next))
        else {
          waiting.current = []
          refusedTouch.current = newestTouch.current
          told.current.onTrouble(troubleOf("input", answer))
        }
      }
    } finally {
      isSending.current = false
    }
  }, [source, phoneId])
  const press = useCallback(
    (input: PhoneInput, isRepeat = false) => {
      if (isRepeat && waiting.current.length > 0) return
      if (input.kind === "touch" && input.touchId === refusedTouch.current) return
      if (input.kind === "touch") newestTouch.current = input.touchId
      waiting.current = withInput(waiting.current, input, source.limits)
      void send()
    },
    [send, source],
  )
  const paste = useCallback(
    (text: string) => {
      if (text.length > mostPasted)
        return told.current.onTrouble({ words: "That’s too long to paste" })
      const pieces = pastedPieces(text, source.limits)
      if (!isRoomFor(waiting.current, pieces.length))
        return told.current.onTrouble({
          words: "Still busy. Paste it again",
        })
      pieces.forEach((piece) => press(piece))
    },
    [press, source],
  )
  return { press, paste }
}
