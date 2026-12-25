import type { Feature, State } from "@nessalabs/lightbox"
import { PopupFrame, type PopupSite } from "./popup-window"
import "./browser-view.css"

const long = `https://accounts.sign-in.test.${"a-very-long-name.".repeat(9)}real-site.test/`

function Framed({ site }: { site: PopupSite }) {
  return (
    <section className="workspace-browser" style={{ height: 560 }}>
      <div className="workspace-browser-page">
        <PopupFrame
          popup={{ id: 1, size: { width: 480, height: 420 } }}
          site={site}
          onClose={() => undefined}
        >
          <div className="browser-popup-page" />
        </PopupFrame>
      </div>
    </section>
  )
}

export default {
  title: "Browser/Site window",
  about: "The frame around a window a web page opened, such as a sign-in.",
  widths: [1280],
} satisfies Feature

export const SignIn: State = {
  render: () => (
    <Framed
      site={{
        url: "https://accounts.google.com/signin",
        favicon: null,
        title: "Sign in - Google Accounts",
      }}
    />
  ),
}

export const Loading: State = {
  render: () => <Framed site={{ url: "", favicon: null, title: null }} />,
}

export const LongAddress: State = {
  render: () => <Framed site={{ url: long, favicon: null, title: null }} />,
}
