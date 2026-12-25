import type { Feature, State } from "@nessalabs/lightbox"
import { useEffect, useState } from "react"
import { ClockProvider } from "../../clock"
import { answerOutsideApp } from "./browser-everyday"
import { usePageSwipe } from "./page-swipe"
import "./browser-view.css"

const pages = [
  { url: "https://news.ycombinator.com/", title: "Hacker News" },
  {
    url: "https://developer.apple.com/design/human-interface-guidelines/gestures",
    title: "Gestures | Apple Developer Documentation",
  },
  { url: "https://react.dev/reference/react", title: "React Reference Overview" },
  { url: "https://x.com/home", title: "" },
]

const frame = 16

type Hand = { frames: number }

function Fingers({ hand, side, further }: { hand: Hand; side: 1 | -1; further: number }) {
  useEffect(() => {
    let hear = (_: unknown) => {}
    answerOutsideApp({
      answer: (query) => (query.kind === "trail" ? { kind: "trail", rows: pages } : null),
      listen: (_, handler) => {
        hear = handler
        return () => undefined
      },
    })
    const fingers = setInterval(() => {
      const step = (hand.frames += 1)
      const dx = step === 5 ? 80 : step === 40 ? further : 0
      if (step === 120) clearInterval(fingers)
      if (step >= 4)
        hear({
          key: "page",
          fingers: step === 4 ? "began" : "moved",
          dx: dx * side,
          dy: 0,
        })
    }, frame)
    return () => {
      clearInterval(fingers)
      answerOutsideApp(null)
    }
  }, [hand, side, further])
  const { layer } = usePageSwipe({
    key: () => "page",
    can: () => ({ back: true, forward: true }),
    go: () => undefined,
    takeKeyboard: () => undefined,
  })
  return (
    <section className="workspace-browser" style={{ height: 420 }}>
      <div className="workspace-browser-page workspace-browser-sample">{layer}</div>
    </section>
  )
}

function Swiped(props: { side: 1 | -1; further: number }) {
  const [hand] = useState<Hand>(() => ({ frames: 0 }))
  return (
    <ClockProvider now={() => 1_700_000_000_000} elapsed={() => hand.frames * frame}>
      <Fingers hand={hand} {...props} />
    </ClockProvider>
  )
}

export default {
  title: "Browser/Swipe between pages",
  about: "What a sideways swipe over a browser page draws while fingers are down.",
  widths: [720],
} satisfies Feature

export const Back: State = { render: () => <Swiped side={1} further={0} /> }

export const Forward: State = { render: () => <Swiped side={-1} further={0} /> }

export const PagesBefore: State = { render: () => <Swiped side={1} further={60} /> }

export const PagesAfter: State = { render: () => <Swiped side={-1} further={60} /> }
