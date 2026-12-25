import type { Feature } from "@nessalabs/lightbox"
import type { ReactNode } from "react"
import { ClockProvider } from "../../clock"
import { BrowserNotices, NoticeShown } from "./browser-notices"
import { PermissionMemory, PermissionPrompt } from "./browser-permission"
import { noTint, stepTint } from "./model/page-tint"
import { pageTintProps } from "./page-tint-props"
import "./browser-view.css"

export default {
  title: "Browser/Notices",
  about: "The one line under the browser's bar, in the page's color.",
  widths: [420, 900],
} satisfies Feature

const colors = [null, "#751a0c", "#ffffff", "#1a73e8", "#0d1117"]

const shown = (notice: ReactNode) => ({
  render: () => (
    <ClockProvider now={() => 1_700_000_000_000} elapsed={() => 0}>
      <div style={{ display: "grid", gap: 12 }}>
        {colors.map((color) => {
          const tint = stepTint(noTint, {
            kind: "read",
            cause: "clock",
            url: "https://a.test/",
            color,
          })
          return (
            <section key={color} className="workspace-browser" style={{ height: 120 }}>
              <div className="workspace-browser-toolbar" {...pageTintProps(tint)}>
                <span className="browser-address">a.test</span>
              </div>
              <BrowserNotices tint={tint}>{notice}</BrowserNotices>
              <div className="workspace-browser-page" style={pageTintProps(tint).style} />
            </section>
          )
        })}
      </div>
    </ClockProvider>
  ),
})

const nothing = () => undefined
const said = (message: string) => (
  <NoticeShown
    notice={{ kind: "said", message }}
    onOpenInBrowser={nothing}
    onClose={nothing}
  />
)

export const BlockedAddress = shown(said("This page tried to open a blocked address."))
export const LongMessage = shown(
  said(
    "Cloud connection closed. Enter the cloud localhost address to reconnect, then open the page at https://internal.example.com/dashboards/production/overview again.",
  ),
)
export const Passkey = shown(
  <NoticeShown
    notice={{ kind: "passkey" }}
    onOpenInBrowser={nothing}
    onClose={nothing}
  />,
)
export const Permission = shown(
  <PermissionPrompt
    origin="https://meet.example.com"
    prompt="microphone"
    onAllow={nothing}
    onDeny={nothing}
  />,
)
export const RememberedAnswers = shown(
  <PermissionMemory
    rows={[
      { prompt: "microphone", answer: "allow" },
      { prompt: "camera", answer: "deny" },
    ]}
    onReset={nothing}
  />,
)
export const SeveralAtOnce = shown(
  <>
    <PermissionPrompt
      origin="https://meet.example.com"
      prompt="microphone"
      onAllow={nothing}
      onDeny={nothing}
    />
    {said("This page tried to open a blocked address.")}
  </>,
)
