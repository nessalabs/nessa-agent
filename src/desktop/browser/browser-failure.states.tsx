import type { Feature } from "@nessalabs/lightbox"
import { useEffect } from "react"
import { ClipboardProvider } from "../../conversation"
import { BrowserBoundary } from "./browser-failure"
import "./browser-view.css"

export default {
  title: "Browser/Failure",
  about: "What the in-app browser pane shows when it fails, with Try again.",
  widths: [480, 900],
} satisfies Feature

function Failing({ fail, message }: { fail: (cause: unknown) => void; message: string }) {
  useEffect(() => fail(new Error(message)), [fail, message])
  return null
}

const pane = (message: string) => ({
  tags: ["error"],
  render: () => (
    <div style={{ blockSize: 420, display: "grid" }}>
      <ClipboardProvider write={(text) => navigator.clipboard.writeText(text)}>
        <BrowserBoundary aria-label="Browser">
          {(fail) => <Failing fail={fail} message={message} />}
        </BrowserBoundary>
      </ClipboardProvider>
    </div>
  ),
})

export const ShortReason = pane("net::ERR_NAME_NOT_RESOLVED")
export const LongReason = pane(
  "The page at https://internal.example.com/dashboards/production/overview?range=7d refused to load inside Nessa because its owner forbids being shown in another app.",
)
