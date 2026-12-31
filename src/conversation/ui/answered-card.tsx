import { Check } from "lucide-react"
import { answeredFields, answeredFraming, type AnsweredAsk } from "../model/answered-ask"
import "./answered-card.css"

export function AnsweredCard({ ask }: { ask: AnsweredAsk }) {
  const framing = answeredFraming(ask)
  return (
    <section
      className="answered-card"
      aria-label="Answered question"
      data-answered-question=""
    >
      {framing ? <p className="answered-card-framing">{framing}</p> : null}
      {answeredFields(ask).map(({ key, prompt, options, ownWords, skipped }) => (
        <div key={key} className="answered-card-field">
          <p className="answered-card-prompt">{prompt}</p>
          {options.length > 0 || ownWords ? (
            <ul role="list">
              {options.map(({ label, picked }, index) => (
                <li key={index} data-picked={picked || undefined}>
                  {picked ? <Check aria-hidden="true" /> : null}
                  <span>{label}</span>
                  {picked ? <span className="sr-only">, picked</span> : null}
                </li>
              ))}
              {ownWords ? (
                <li data-picked="" data-own-words="">
                  <Check aria-hidden="true" />
                  <span>“{ownWords}”</span>
                  <span className="sr-only">, in your own words</span>
                </li>
              ) : null}
            </ul>
          ) : null}
          {skipped ? <p className="answered-card-skipped">Skipped</p> : null}
        </div>
      ))}
    </section>
  )
}
