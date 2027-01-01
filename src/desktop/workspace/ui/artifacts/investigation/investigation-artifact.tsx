import { createContext, useContext, useMemo, useState, type ReactNode } from "react"
import { ArrowUpRight, Check, ChevronDown } from "lucide-react"
import { Button } from "@nessa-ui/react/button"
import { LoadingText } from "@nessa-ui/react/loading-text"
import { tooltip } from "../../../../ui/tooltip"
import {
  readInvestigation,
  type Claim,
  type Evidence,
  type History,
  type Investigation,
} from "../../../model/investigation/investigation"
import {
  chainOf,
  correctionOf,
  evidenceWords,
  headline,
  many,
  secondLookWords,
  stateWords,
  touchesWords,
  unseenWords,
  wentIn,
  wentWords,
} from "../../../model/investigation/wording"
import "./investigation.css"

interface Lines {
  readonly opened: ReadonlySet<string>
  readonly toggle: (id: string) => void
  readonly onOpenLink: (url: string) => void
}

const LinesContext = createContext<Lines>({
  opened: new Set(),
  toggle: () => {},
  onOpenLink: () => {},
})

const evidenceAtFirst = 2

function Line({
  id,
  say,
  note,
  children,
}: {
  id: string
  say: string
  note?: string
  children: () => ReactNode
}) {
  const { opened, toggle } = useContext(LinesContext)
  const isOpen = opened.has(id)
  return (
    <div className="investigation-line" data-investigation-line={id}>
      <button
        type="button"
        className="investigation-line-head"
        aria-expanded={isOpen}
        onClick={() => toggle(id)}
      >
        <span className="investigation-line-say">{say}</span>
        {note ? <span className="investigation-line-note">{note}</span> : null}
        <ChevronDown aria-hidden="true" className="investigation-chevron" />
      </button>
      {isOpen ? <div className="investigation-line-body">{children()}</div> : null}
    </div>
  )
}

function WebLink({ url, children }: { url: string; children: ReactNode }) {
  const { onOpenLink } = useContext(LinesContext)
  return (
    <a
      className="investigation-source"
      href={url}
      onClick={(event) => {
        event.preventDefault()
        onOpenLink(url)
      }}
    >
      {children}
      <ArrowUpRight aria-hidden="true" />
    </a>
  )
}

function Words({ evidence }: { evidence: Evidence }) {
  const found = evidence.lookedUp?.found
  if (evidence.kind === "said")
    return <p className="investigation-said">{evidence.text}</p>
  const first = (found?.line ?? 1) - (found?.before.length ?? 0)
  const lines = found
    ? [...found.before, found.hit, ...found.after].map((text, index) => ({
        number: first + index,
        text,
        isHit: index === found.before.length,
      }))
    : evidence.text.split("\n").map((text) => ({ number: undefined, text, isHit: true }))
  return (
    <pre className="investigation-words" data-looked-up={found ? "" : undefined}>
      {lines.map(({ number, text, isHit }, index) => (
        <span
          key={index}
          className="investigation-word-line"
          data-hit={isHit ? "" : undefined}
        >
          {number === undefined ? null : (
            <span className="investigation-number">{number}</span>
          )}
          <span>{text || " "}</span>
        </span>
      ))}
    </pre>
  )
}

function EvidenceItem({ evidence }: { evidence: Evidence }) {
  const from = evidence.path ?? (evidence.url ? "Where it is from" : undefined)
  return (
    <div className="investigation-evidence" data-evidence={evidence.kind}>
      {evidence.shows ? <p>{evidence.shows}</p> : null}
      <Words evidence={evidence} />
      <p className="investigation-from">
        {from ? (
          evidence.url ? (
            <WebLink url={evidence.url}>{from}</WebLink>
          ) : (
            <span className="investigation-path">{from}</span>
          )
        ) : null}
        <span>{evidenceWords(evidence)}</span>
      </p>
    </div>
  )
}

function EvidenceList({ id, evidence }: { id: string; evidence: readonly Evidence[] }) {
  const { opened, toggle } = useContext(LinesContext)
  const more = `${id} more`
  const left = evidence.length - evidenceAtFirst
  const isWhole = left <= 1 || opened.has(more)
  return (
    <>
      {(isWhole ? evidence : evidence.slice(0, evidenceAtFirst)).map((one, index) => (
        <EvidenceItem key={index} evidence={one} />
      ))}
      {isWhole ? null : (
        <button
          type="button"
          className="investigation-quiet"
          onClick={() => toggle(more)}
        >{`Show ${left} more`}</button>
      )}
    </>
  )
}

function Proof({ id, evidence }: { id: string; evidence: readonly Evidence[] }) {
  const { opened, toggle } = useContext(LinesContext)
  if (evidence.length === 0) return null
  const isOpen = opened.has(id)
  return (
    <>
      <button
        type="button"
        className="investigation-quiet"
        aria-expanded={isOpen}
        onClick={() => toggle(id)}
      >
        {isOpen ? "Hide the evidence" : "See the evidence"}
      </button>
      {isOpen ? <EvidenceList id={id} evidence={evidence} /> : null}
    </>
  )
}

function Item({
  say,
  why,
  children,
}: {
  say: string
  why?: string
  children?: ReactNode
}) {
  return (
    <div className="investigation-item">
      <p className="investigation-item-say">{say}</p>
      {why ? <p>{why}</p> : null}
      {children}
    </div>
  )
}

function HistoryPicture({
  history,
  investigation,
}: {
  history: History
  investigation: Investigation
}) {
  const { onOpenLink } = useContext(LinesContext)
  return (
    <figure className="investigation-history" data-investigation-history="">
      <figcaption>{history.title}</figcaption>
      {history.rows.map((row, at) => (
        <div key={at} className="investigation-row">
          <span className="investigation-row-name">{row.name}</span>
          <div className="investigation-cells">
            {row.cells.map(({ went, label, url }, index) => {
              const shared = {
                className: "investigation-cell",
                "data-went": went,
                "aria-label": `${row.name}, ${label}`,
                ...tooltip(label, { side: "above" }),
              }
              return url ? (
                <a
                  key={index}
                  {...shared}
                  href={url}
                  onClick={(event) => {
                    event.preventDefault()
                    onOpenLink(url)
                  }}
                />
              ) : (
                <span key={index} {...shared} role="img" />
              )
            })}
          </div>
        </div>
      ))}
      <div className="investigation-key">
        {wentIn(investigation).map((went) => (
          <span key={went}>
            <span className="investigation-cell" data-went={went} aria-hidden="true" />
            {wentWords[went]}
          </span>
        ))}
      </div>
    </figure>
  )
}

function ClaimLine({
  claim,
  investigation,
  link,
  isGuess = false,
}: {
  claim: Claim
  investigation: Investigation
  link?: string
  isGuess?: boolean
}) {
  const fix = correctionOf(investigation, claim.id)
  return (
    <li data-claim={claim.id} data-guess={isGuess ? "" : undefined}>
      <span className="investigation-dot" aria-hidden="true">
        <Check />
      </span>
      <Line
        id={`claim ${claim.id}`}
        say={claim.say}
        note={fix ? "Corrected by a second agent" : undefined}
      >
        {() => (
          <>
            {fix ? (
              <p className="investigation-fix">
                At first it said: <s>{fix.before}</s>
                <br />
                {fix.why}
              </p>
            ) : null}
            <EvidenceList id={`claim ${claim.id}`} evidence={claim.evidence} />
          </>
        )}
      </Line>
      {link ? <p className="investigation-tie">{link}</p> : null}
    </li>
  )
}

function Claims({ investigation }: { investigation: Investigation }) {
  const { claims, state } = investigation
  const { lines, apart } = useMemo(() => chainOf(claims), [claims])
  if (claims.length === 0) return null
  return (
    <section>
      <h2>
        {state === "looking" || state === "not_found" ? "What is certain" : "How we know"}
      </h2>
      {lines.length > 0 ? (
        <ol className="investigation-chain" data-investigation-chain="">
          {lines.map(({ claim, link, isGuess }) => (
            <ClaimLine
              key={claim.id}
              claim={claim}
              investigation={investigation}
              link={link}
              isGuess={isGuess}
            />
          ))}
        </ol>
      ) : null}
      {apart.length > 0 ? (
        <ul className="investigation-apart">
          {apart.map((claim) => (
            <ClaimLine key={claim.id} claim={claim} investigation={investigation} />
          ))}
        </ul>
      ) : null}
    </section>
  )
}

function Ideas({ investigation }: { investigation: Investigation }) {
  return investigation.ideas.map(({ say, wouldSettle, evidence }, index) => (
    <Item
      key={index}
      say={say}
      why={wouldSettle ? `To settle it: ${wouldSettle}` : undefined}
    >
      <Proof id={`idea ${index}`} evidence={evidence} />
    </Item>
  ))
}

function More({ investigation }: { investigation: Investigation }) {
  const { state, ideas, ruledOut, notSeen, looseEnds, secondLook, improve } =
    investigation
  const isAnswered = state !== "looking" && state !== "not_found"
  return (
    <section className="investigation-more">
      {isAnswered && ideas.length > 0 ? (
        <Line id="ideas" say={`${many(ideas.length, "question")} still open`}>
          {() => <Ideas investigation={investigation} />}
        </Line>
      ) : null}
      {ruledOut.length > 0 ? (
        <Line
          id="ruled out"
          say={`${many(ruledOut.length, "other explanation")} ruled out`}
        >
          {() =>
            ruledOut.map(({ say, why, evidence }, index) => (
              <Item key={index} say={say} why={why}>
                <Proof id={`ruled out ${index}`} evidence={evidence} />
              </Item>
            ))
          }
        </Line>
      ) : null}
      {notSeen.length > 0 ? (
        <Line
          id="not seen"
          say={`${many(notSeen.length, "thing")} the agent did not see`}
        >
          {() =>
            notSeen.map(({ what, why, matters }, index) => (
              <Item
                key={index}
                say={what}
                why={[unseenWords[why], matters].filter(Boolean).join(" ")}
              />
            ))
          }
        </Line>
      ) : null}
      {looseEnds.length > 0 ? (
        <Line id="loose ends" say={many(looseEnds.length, "loose end")}>
          {() => looseEnds.map((say, index) => <Item key={index} say={say} />)}
        </Line>
      ) : null}
      {improve.length > 0 ? (
        <Line
          id="improve"
          say={`${many(improve.length, "idea")} to make this quicker next time`}
        >
          {() =>
            improve.map(({ say, helps }, index) => (
              <Item
                key={index}
                say={say}
                why={
                  helps === "everywhere"
                    ? "Helps everywhere."
                    : "Helps with this problem only."
                }
              />
            ))
          }
        </Line>
      ) : null}
      {!isAnswered ? null : secondLook && secondLook.corrections.length > 0 ? (
        <Line id="second look" say={secondLookWords(investigation)}>
          {() =>
            secondLook.corrections.map(({ before, why }, index) => (
              <Item key={index} say={why} why={`Before: ${before}`} />
            ))
          }
        </Line>
      ) : (
        <p className="investigation-alone">{secondLookWords(investigation)}</p>
      )}
    </section>
  )
}

export function InvestigationView({
  investigation,
  onOpenLink,
  onAsk,
  initial = [],
}: {
  investigation: Investigation
  onOpenLink: (url: string) => void
  onAsk?: (step: string) => void
  initial?: readonly string[]
}) {
  const [opened, setOpened] = useState<ReadonlySet<string>>(() => new Set(initial))
  const lines = useMemo<Lines>(
    () => ({
      opened,
      onOpenLink,
      toggle: (id) =>
        setOpened((before) => {
          const after = new Set(before)
          if (!after.delete(id)) after.add(id)
          return after
        }),
    }),
    [opened, onOpenLink],
  )
  const { state, now, summary, tried, history, next } = investigation
  const changed = correctionOf(investigation, undefined)
  return (
    <LinesContext value={lines}>
      <div className="investigation" data-investigation={state}>
        <article className="investigation-page">
          <header>
            {state === "looking" ? (
              <LoadingText className="investigation-state" announce={false}>
                {stateWords(investigation)}
              </LoadingText>
            ) : (
              <p className="investigation-state">{stateWords(investigation)}</p>
            )}
            <h1>{headline(investigation)}</h1>
            {summary ? <p className="investigation-summary">{summary}</p> : null}
            {state === "looking" ? (
              <p
                className="investigation-now"
                data-investigation-now=""
                aria-live="polite"
              >
                {now ? `Now: ${now}` : ""}
              </p>
            ) : null}
          </header>
          {changed ? (
            <p className="investigation-fix">
              This answer changed after a second look. At first it said:{" "}
              <s>{changed.before}</s>
              <br />
              {changed.why}
            </p>
          ) : null}
          {tried ? (
            <p className="investigation-fix">
              {tried.held ? null : <strong>It did not hold. </strong>}
              {tried.say}
            </p>
          ) : null}
          {history && history.rows.length > 0 ? (
            <HistoryPicture history={history} investigation={investigation} />
          ) : null}
          {(state === "not_found" || state === "looking") &&
          investigation.ideas.length > 0 ? (
            <section>
              <h2>What it could be</h2>
              <Ideas investigation={investigation} />
            </section>
          ) : null}
          <Claims investigation={investigation} />
          {next ? (
            <section className="investigation-next" data-investigation-next="">
              <div>
                <h2>{state === "found" ? "Next" : "What would settle it"}</h2>
                <p>{next.do}</p>
                <p className="investigation-touches">{touchesWords[next.touches]}</p>
              </div>
              {onAsk ? (
                <Button size="sm" onClick={() => onAsk(next.do)}>
                  Ask in the chat
                </Button>
              ) : null}
            </section>
          ) : null}
          <More investigation={investigation} />
        </article>
      </div>
    </LinesContext>
  )
}

export function InvestigationArtifact({
  text,
  onOpenLink,
  onAsk,
}: {
  text: string
  onOpenLink: (url: string) => void
  onAsk?: (step: string) => void
}) {
  const investigation = useMemo(() => readInvestigation(text), [text])
  if (!investigation)
    return (
      <div className="investigation-unreadable">
        <p>This investigation cannot be shown.</p>
      </div>
    )
  return (
    <InvestigationView
      investigation={investigation}
      onOpenLink={onOpenLink}
      onAsk={onAsk}
    />
  )
}
