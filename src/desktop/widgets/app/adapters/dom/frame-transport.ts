import { readEnvelope, type Outgoing } from "../../model/json-rpc"
import { readFromFrame, type FromFrame } from "../../model/messages"

export interface FrameTransport {
  post(message: Outgoing): void
  close(): void
}

export function frameTransport(
  frame: HTMLIFrameElement,
  sandboxOrigin: string,
  deliver: (message: FromFrame) => void,
): FrameTransport {
  let open = true
  const view = frame.ownerDocument.defaultView
  const listener = (event: MessageEvent) => {
    if (!open || event.source === null || event.source !== frame.contentWindow) return
    if (event.origin !== sandboxOrigin) return
    deliver(readFromFrame(readEnvelope(event.data)))
  }
  view?.addEventListener("message", listener)
  return {
    post(message) {
      if (open) frame.contentWindow?.postMessage(message, sandboxOrigin)
    },
    close() {
      open = false
      view?.removeEventListener("message", listener)
    },
  }
}
