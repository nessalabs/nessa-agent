import { useCallback, useState } from "react"
import { SearchField } from "@nessa-ui/react/search-field"
import { ChoiceMenu, type ChoiceOption } from "../../ui/choice-menu"
import { useTyped } from "../../ui/use-typed"
import { wholeLabel as count } from "../../model/counts"
import type { ScorecardSource } from "../application/ports"
import {
  firstGroups,
  type ChatSpot,
  type ToolAsk,
  type ToolGroup,
  type ToolSection,
  type ToolShow,
} from "../model/scorecard"
import { sectionNames, showNames } from "../model/words"
import { PartedList } from "./parted-list"
import { ReadPage } from "./read-page"
import { ToolGroupRow } from "./tool-group-row"
import { askedWith, useLatest } from "./use-latest"
import { useParts } from "./use-parts"

const shows = (Object.keys(showNames) as ToolShow[]).map(
  (id): ChoiceOption<ToolShow> => ({ id, label: showNames[id] }),
)

export function ToolsTab({
  source,
  sessionId,
  ask,
  onAsk,
  onShowInChat,
}: {
  source: ScorecardSource
  sessionId: string
  ask: ToolAsk
  onAsk: (ask: ToolAsk) => void
  onShowInChat: (spot: ChatSpot) => void
}) {
  const [typed, setTyped] = useTyped(
    ask.find,
    useCallback((find) => onAsk({ ...ask, find }), [ask, onAsk]),
  )
  const [open, setOpen] = useState<string>()
  const read = useLatest(
    JSON.stringify(ask),
    useCallback(
      async () => askedWith(ask, await source.tools(sessionId, ask, firstGroups(ask))),
      [source, sessionId, ask],
    ),
  )
  return (
    <>
      <div className="scorecard-filters">
        <SearchField
          size="sm"
          className="scorecard-find"
          aria-label="Find a file or command"
          placeholder="Find a file or command"
          value={typed}
          onValueChange={setTyped}
        />
        <ChoiceMenu
          label="Show"
          value={ask.show}
          options={shows}
          onChange={(show) => onAsk({ find: typed, show })}
        />
      </div>
      <ReadPage read={read}>
        {({ ask: shown, answer: sections }) =>
          sections.some(({ groups }) => groups.items.length > 0) ? (
            <div aria-busy={read.isWaiting || undefined}>
              {sections
                .filter(({ groups }) => groups.items.length > 0)
                .map((section) => (
                  <Section
                    key={section.id}
                    source={source}
                    sessionId={sessionId}
                    ask={shown}
                    onMoved={read.again}
                    section={section}
                    open={open}
                    onOpen={setOpen}
                    onShowInChat={onShowInChat}
                  />
                ))}
            </div>
          ) : (
            <p className="scorecard-note" role="status">
              {shown.find.trim()
                ? "Nothing matches."
                : shown.show === "failed"
                  ? "Nothing failed."
                  : "No tool calls yet."}
            </p>
          )
        }
      </ReadPage>
    </>
  )
}

function Section({
  source,
  sessionId,
  ask,
  onMoved,
  section,
  open,
  onOpen,
  onShowInChat,
}: {
  source: ScorecardSource
  sessionId: string
  ask: ToolAsk
  onMoved: () => void
  section: ToolSection
  open: string | undefined
  onOpen: (key: string | undefined) => void
  onShowInChat: (spot: ChatSpot) => void
}) {
  const { id } = section
  const parts = useParts<ToolGroup>(
    section.groups,
    useCallback(
      (after) => source.moreTools(sessionId, ask, id, after),
      [source, sessionId, ask, id],
    ),
    onMoved,
  )
  return (
    <section
      className="scorecard-section"
      data-section={id}
      aria-label={sectionNames[id]}
    >
      <h4>
        {sectionNames[id]}
        <span>{count(section.count)}</span>
      </h4>
      <PartedList
        parts={parts}
        label={sectionNames[id]}
        className="scorecard-list"
        render={(group) => (
          <ToolGroupRow
            key={group.key}
            source={source}
            sessionId={sessionId}
            group={group}
            isStillFailing={id === "failing"}
            isOpen={open === group.key}
            onOpen={(isOpen) => onOpen(isOpen ? group.key : undefined)}
            onShowInChat={onShowInChat}
          />
        )}
      />
    </section>
  )
}
