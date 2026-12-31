import type { Feature, PlayContext, State } from "@nessalabs/lightbox"
import { useState } from "react"
import { DictationProvider } from "../dictation"
import { sampleDictation } from "../../dictation/fixture/sample-dictation"
import QuoteCard from "../ui/quote-card"
import { elementPassage } from "./model/page-element"
import "./browser-view.css"
import "./pointing.css"

const picked = elementPassage(
  {
    mark: "1-1",
    x: 0.4,
    y: 0.3,
    kind: "button",
    name: "Save changes",
    label: "button#save.primary",
    selector: "#save",
    width: 134,
    height: 40,
    styles: "color: rgb(255, 255, 255); background-color: rgb(28, 124, 84)",
    html: '<button id="save" class="primary">Save changes</button>',
  },
  { names: ["SettingsForm", "App"], source: "/src/settings-form.tsx:42" },
  "http://localhost:4173/settings",
)

function Commented({ said }: { said: string }) {
  const [comment, setComment] = useState(said)
  const [dictation] = useState(() => sampleDictation())
  const [anchor, setAnchor] = useState<HTMLElement | null>(null)
  return (
    <DictationProvider dictation={dictation}>
      <section
        className="workspace-browser"
        style={{ position: "relative", height: 320 }}
      >
        <span
          ref={setAnchor}
          className="workspace-browser-pointed"
          style={{ left: "40%", top: "20%" }}
        />
        {anchor ? (
          <QuoteCard
            passage={{ ...picked, comment }}
            anchor={anchor}
            isNew
            onClose={() => undefined}
            onEdit={(text) => {
              setComment(text)
              return true
            }}
            onRemove={() => undefined}
          />
        ) : null}
      </section>
    </DictationProvider>
  )
}

export default {
  title: "Browser/Comment on an element",
  about: "The box beside an element picked on a page, for what should change there.",
  widths: [720],
} satisfies Feature

const shown = ({ find }: PlayContext) => find("[data-quote-card]").then(() => {})

export const Empty: State = { render: () => <Commented said="" />, play: shown }

export const Written: State = {
  render: () => <Commented said="Make this the brand blue" />,
  play: shown,
}
