import {
  createContext,
  useContext,
  useId,
  useMemo,
  useState,
  type KeyboardEvent,
  type ReactNode,
} from "react"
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
  chainsOf,
  correctionOf,
  evidenceWords,
  headline,
  isLookedUp,
  many,
  notRightWords,
  nowWords,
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
  readonly onAsk?: (words: string) => void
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
  under = [],
  sayId,
  children,
}: {
  id: string
  say: string
  sayId?: string
  note?: string
  under?: readonly string[]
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
        <span className="investigation-line-say">
          <span id={sayId}>{say}</span>
          {under.map((words, index) => (
            <span key={index} className="investigation-line-under">
              {words}
            </span>
          ))}
        </span>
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
  const isLong = left > 1
  const isWhole = !isLong || opened.has(more)
  return (
    <>
      {(isWhole ? evidence : evidence.slice(0, evidenceAtFirst)).map((one, index) => (
        <EvidenceItem key={index} evidence={one} />
      ))}
      {isLong ? (
        <button
          type="button"
          className="investigation-quiet"
          aria-expanded={isWhole}
          onClick={() => toggle(more)}
        >
          {isWhole ? "Show fewer" : `Show ${left} more`}
        </button>
      ) : null}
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

function moveAlong(event: KeyboardEvent<HTMLElement>) {
  const step = { ArrowLeft: -1, ArrowRight: 1 }[event.key]
  if (step === undefined || !(event.target instanceof HTMLElement)) return
  const cells = [...event.currentTarget.children]
  const next = cells[cells.indexOf(event.target) + step]
  if (!(next instanceof HTMLElement)) return
  event.preventDefault()
  next.focus()
}

function HistoryRow({ name, cells }: History["rows"][number]) {
  const { onOpenLink } = useContext(LinesContext)
  const [reached, setReached] = useState<number>()
  const stop = Math.min(reached ?? cells.length - 1, cells.length - 1)
  return (
    <div className="investigation-row">
      <span className="investigation-row-name">{name}</span>
      <div
        className="investigation-cells"
        role="group"
        aria-label={name}
        onKeyDown={moveAlong}
      >
        {cells.map(({ went, label, url }, index) => {
          const shared = {
            className: "investigation-cell",
            "data-went": went,
            "aria-label": `${wentWords[went]}. ${label}`,
            tabIndex: index === stop ? 0 : -1,
            onFocus: () => setReached(index),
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
  )
}

function HistoryPicture({
  history,
  investigation,
}: {
  history: History
  investigation: Investigation
}) {
  return (
    <figure className="investigation-history" data-investigation-history="">
      <figcaption>{history.title}</figcaption>
      {history.rows.map((row, at) => (
        <HistoryRow key={at} {...row} />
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
  links,
  leads,
  isGuess = false,
}: {
  claim: Claim
  investigation: Investigation
  links?: readonly string[]
  leads?: string
  isGuess?: boolean
}) {
  const { onAsk } = useContext(LinesContext)
  const sayId = useId()
  const fix = correctionOf(investigation, claim.id)
  return (
    <li data-claim={claim.id} data-guess={isGuess ? "" : undefined}>
      <span
        className="investigation-dot"
        data-looked-up={isLookedUp(claim) ? "" : undefined}
        aria-hidden="true"
      >
        {isLookedUp(claim) ? <Check /> : null}
      </span>
      <Line
        id={`claim ${claim.id}`}
        say={claim.say}
        sayId={sayId}
        note={fix ? "Corrected by a second agent" : undefined}
        under={links}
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
            {onAsk ? (
              <button
                type="button"
                className="investigation-quiet investigation-correct"
                aria-describedby={sayId}
                onClick={() => onAsk(notRightWords(claim))}
              >
                Not right? Tell the agent
              </button>
            ) : null}
          </>
        )}
      </Line>
      {leads ? <p className="investigation-leads">{leads}</p> : null}
    </li>
  )
}

function Claims({ investigation }: { investigation: Investigation }) {
  const { claims, state } = investigation
  const { chains, apart } = useMemo(() => chainsOf(claims), [claims])
  if (claims.length === 0) return null
  return (
    <section>
      <h2>
        {state === "looking" || state === "not_found"
          ? "What we have so far"
          : "How we know"}
      </h2>
      {chains.map((lines, index) => (
        <ol key={index} className="investigation-chain" data-investigation-chain="">
          {lines.map(({ claim, links, leads, isGuess }) => (
            <ClaimLine
              key={claim.id}
              claim={claim}
              investigation={investigation}
              links={links}
              leads={leads}
              isGuess={isGuess}
            />
          ))}
        </ol>
      ))}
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
      <Proof id={`idea ${say}`} evidence={evidence} />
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
                <Proof id={`ruled out ${say}`} evidence={evidence} />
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
  isRunning,
  onOpenLink,
  onAsk,
  initial = [],
}: {
  investigation: Investigation
  isRunning: boolean
  onOpenLink: (url: string) => void
  onAsk?: (words: string) => void
  initial?: readonly string[]
}) {
  const [opened, setOpened] = useState<ReadonlySet<string>>(() => new Set(initial))
  const lines = useMemo<Lines>(
    () => ({
      opened,
      onOpenLink,
      onAsk,
      toggle: (id) =>
        setOpened((before) => {
          const after = new Set(before)
          if (!after.delete(id)) after.add(id)
          return after
        }),
    }),
    [opened, onOpenLink, onAsk],
  )
  const { state, summary, tried, history, next } = investigation
  const changed = correctionOf(investigation, undefined)
  return (
    <LinesContext value={lines}>
      <div className="investigation" data-investigation={state}>
        <article className="investigation-page">
          <header>
            {state === "looking" && isRunning ? (
              <LoadingText className="investigation-state" announce={false}>
                {stateWords(investigation, isRunning)}
              </LoadingText>
            ) : (
              <p className="investigation-state">
                {stateWords(investigation, isRunning)}
              </p>
            )}
            <h1>{headline(investigation)}</h1>
            {summary ? <p className="investigation-summary">{summary}</p> : null}
            {state === "looking" ? (
              <p
                className="investigation-now"
                data-investigation-now=""
                aria-live="polite"
              >
                {nowWords(investigation, isRunning)}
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
  isRunning,
  onOpenLink,
  onAsk,
}: {
  text: string
  isRunning: boolean
  onOpenLink: (url: string) => void
  onAsk?: (words: string) => void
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
      isRunning={isRunning}
      onOpenLink={onOpenLink}
      onAsk={onAsk}
    />
  )
}
