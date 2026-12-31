import { useState, useSyncExternalStore } from "react"
import {
  AgentPagesProvider,
  createLivePage,
  type AgentPages,
  type PageLeft,
} from "../../conversation"
import { ChatPreview } from "./chat-preview"

const viewId = "0123456789abcdef0123456789abcdef"
const digest = "sha256:page"
const isDark = () => document.documentElement.classList.contains("dark")
const onTheme = (changed: () => void) => {
  const watch = new MutationObserver(changed)
  watch.observe(document.documentElement, { attributeFilter: ["class"] })
  return () => watch.disconnect()
}
const page = `<style>
body{margin:0;padding:16px;font:14px/20px system-ui;color:CanvasText}
h1{margin:0 0 12px;font-size:34px;line-height:40px}
input{width:100%;accent-color:currentColor}
</style><h1>120</h1><input type="range" aria-label="Tempo">`

const Still: AgentPages["Frame"] = ({ html, title }) => {
  const scheme = useSyncExternalStore(onTheme, isDark) ? "dark" : "light"
  return (
    <iframe
      srcDoc={`<style>:root{color-scheme:${scheme}}</style>${html}`}
      title={title}
      sandbox=""
      style={{ colorScheme: scheme }}
    />
  )
}

const leaves = (why: PageLeft): AgentPages["Frame"] =>
  function Leaves({ onLeft }) {
    return <button ref={() => onLeft(why)} />
  }

const pagesFor = (state: string): AgentPages => ({
  live: createLivePage(undefined, state === "stopped" ? [`${viewId}:${digest}`] : []),
  Frame: state === "took-keys" ? leaves("took-keys") : Still,
  read: () =>
    state === "refused"
      ? Promise.reject(new Error("not held"))
      : Promise.resolve(new Blob([page])),
})

export function PagePreview({ name }: { name: string }) {
  const [pages] = useState(() => pagesFor(name))
  return (
    <AgentPagesProvider value={pages}>
      <ChatPreview
        asked="make me something to tap a tempo with"
        answered="Here you go."
        running={false}
        shows={{
          views: [
            {
              viewId,
              version: "1.0",
              state: name === "answered" ? "answered" : "open",
              ...(name === "answered" ? { pressed: "keep" } : {}),
              kind: "page",
              page: {
                artifactId: "0123456789abcdef0123456789abcdef",
                title: "Tempo tapper",
                height: "short",
                file: { name: "tempo.html", version: 1, digest, size: 200 },
              },
              actions: [
                {
                  id: "keep",
                  label: name === "long" ? "Keep it at this tempo" : "Keep it",
                  answer: "Keep it.",
                },
                {
                  id: "change",
                  label: name === "long" ? "Make the numbers larger" : "Change it",
                  answer: "Change it.",
                },
              ],
              fallback: "A page is ready.",
            },
          ],
        }}
      />
    </AgentPagesProvider>
  )
}
