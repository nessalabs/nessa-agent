import { useId, useState } from "react"
import { Check, ChevronRight } from "lucide-react"
import { answeredFields, answeredFraming, type AnsweredAsk } from "../model/answered-ask"
import { shownLetter } from "../model/option-letter"
import "./option-letter.css"
import "./answered-card.css"

export function AnsweredCard({ ask }: { ask: AnsweredAsk }) {
  const [open, setOpen] = useState(false)
  const id = useId()
  const framing = answeredFraming(ask)
  return (
    <section
      className="answered-card"
      aria-label="Answered question"
      data-answered-question=""
    >
      {answeredFields(ask).map(({ key, prompt, options, ownWords, skipped }, at) => (
        <div key={key} className="answered-card-field">
          {at === 0 ? (
            <button
              type="button"
              className="answered-card-head"
              aria-expanded={open}
              aria-controls={id}
              onClick={() => setOpen(!open)}
            >
              <span>{prompt}</span>
              <ChevronRight aria-hidden="true" />
            </button>
          ) : (
            <p className="answered-card-head">
              <span>{prompt}</span>
            </p>
          )}
          {at === 0 && open && framing ? (
            <p className="answered-card-framing">{framing}</p>
          ) : null}
          <ul role="list" id={at === 0 ? id : undefined}>
            {options.map(({ label, picked }, index) =>
              open || picked ? (
                <li key={index} data-picked={picked || undefined}>
                  <kbd className="option-letter">{shownLetter(options, index)}</kbd>
                  <span>{label}</span>
                  {picked ? <Check aria-hidden="true" /> : null}
                  {picked ? <b className="sr-only">, picked</b> : null}
                </li>
              ) : null,
            )}
            {ownWords ? (
              <li data-picked="" data-own-words="">
                <span>{ownWords}</span>
                <Check aria-hidden="true" />
                <b className="sr-only">, in your own words</b>
              </li>
            ) : null}
            {skipped ? (
              <li data-skipped="">
                <span>Skipped</span>
              </li>
            ) : null}
          </ul>
        </div>
      ))}
    </section>
  )
}
