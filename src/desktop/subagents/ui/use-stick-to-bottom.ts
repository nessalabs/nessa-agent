import { useLayoutEffect, useRef } from "react"
import {
  followTranscriptEnd,
  watchToolDisclosure,
} from "../../workspace/ui/transcript/tool-disclosure"

export const stickWithin = 40

export function useStickToBottom(identity: string, signature: string) {
  const ref = useRef<HTMLDivElement | null>(null)
  const pinned = useRef(true)
  const seen = useRef(identity)

  const onScroll = () => {
    const node = ref.current
    if (!node) return
    pinned.current = node.scrollHeight - node.scrollTop - node.clientHeight < stickWithin
  }

  useLayoutEffect(() => {
    const node = ref.current
    if (!node) return
    return watchToolDisclosure(node, () => {
      pinned.current =
        node.scrollHeight - node.scrollTop - node.clientHeight < stickWithin
    })
  }, [identity])

  useLayoutEffect(() => {
    if (seen.current !== identity) {
      seen.current = identity
      pinned.current = true
    }
    const node = ref.current
    if (!node) return
    followTranscriptEnd(node, pinned.current)
  }, [identity, signature])

  return { ref, onScroll }
}
