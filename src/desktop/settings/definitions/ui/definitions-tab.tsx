import { useCallback, useContext, useLayoutEffect, useRef, useState } from "react"
import { ReadFailure } from "../../../teams/ui/read-failure"
import { useAnsweredTeamRead } from "../../../teams/ui/use-team-read"
import { ConnectNote } from "../../ui/connect-note"
import { SettingsPageChosen, useOwnHeader } from "../../ui/settings-controls"
import type { DefinitionsGateway } from "../application/ports"
import { sameRef, refKey, type Ref } from "../model/definition"
import { everything } from "../model/listing"
import { usePageFocus } from "../../ui/use-page-focus"
import {
  DefinitionsContext,
  SavedHereContext,
  useDesk,
  useSavedHere,
  type Place,
} from "./definitions-context"
import { DefinitionsList } from "./definitions-list"
import { NewPage, OnePage } from "./one-page"
import "./definitions.css"

function Here({ gateway }: { gateway: DefinitionsGateway }) {
  const [asked, setAsked] = useState(everything)
  const desk = useDesk(gateway)
  const [place, setPlace] = useState<Place>(() => desk.kept?.place ?? { at: "list" })
  const root = useRef<HTMLDivElement>(null)
  const leftAt = useRef(0)
  const chosen = useContext(SettingsPageChosen)
  const [saved, , readAgain] = useAnsweredTeamRead(
    useCallback(async () => {
      const both = await Promise.all([gateway.list("agent"), gateway.list("skill")])
      return both.flat()
    }, [gateway]),
    "saved",
  )
  const [onComputer, , lookAgain] = useAnsweredTeamRead(
    useCallback(() => gateway.found(), [gateway]),
    "found",
  )
  const all = saved.kind === "read" ? saved.value : []
  const here = useSavedHere(gateway, all, desk, readAgain)
  const one =
    place.at === "one" ? all.find((each) => sameRef(each, place.ref)) : undefined
  const isList = place.at === "list" || (place.at === "one" && !one)
  useOwnHeader(!isList)

  const go = (next: Place) => {
    const scroller = root.current?.closest(".settings-scroll")
    if (place.at === "list") leftAt.current = scroller?.scrollTop ?? 0
    setPlace(next)
  }
  useLayoutEffect(() => {
    root.current
      ?.closest(".settings-scroll")
      ?.scrollTo(0, place.at === "list" ? leftAt.current : 0)
  }, [place])
  const [pageChosen, setPageChosen] = useState(chosen)
  if (pageChosen !== chosen) {
    setPageChosen(chosen)
    if (!desk.kept) setPlace({ at: "list" })
  }
  usePageFocus(isList ? "" : `${place.at}:${refKey(place.ref)}`, (left) =>
    isList
      ? `[data-definition="${left.slice(left.indexOf(":") + 1)}"] .defs-open`
      : undefined,
  )

  const goes = {
    onList: () => go({ at: "list" }),
    onOpen: (ref: Ref) => go({ at: "one", ref, tab: "text" }),
  }
  return (
    <SavedHereContext.Provider value={here}>
      <div
        ref={root}
        className="defs"
        data-definitions={saved.kind}
        aria-busy={saved.kind === "reading" || undefined}
      >
        {saved.kind === "failed" ? (
          <ReadFailure text="Agents and skills could not be read." retry={saved.retry} />
        ) : null}
        {saved.kind === "read" && saved.stale ? (
          <ReadFailure
            flush
            text="Agents and skills could not be read again."
            retry={saved.stale.retry}
          />
        ) : null}
        {saved.kind === "read" && isList ? (
          <DefinitionsList
            asked={asked}
            onAsk={setAsked}
            onComputer={onComputer.kind === "read" ? onComputer.value : undefined}
            onLookAgain={lookAgain}
            unread={
              onComputer.kind === "failed" ||
              (onComputer.kind === "read" && onComputer.stale !== undefined)
            }
            onOpen={(item, tab) => go({ at: "one", ref: item, tab: tab ?? "text" })}
            onMake={(ref, look) => go({ at: "new", ref, look })}
          />
        ) : null}
        {place.at === "one" && one ? (
          <OnePage
            key={`${refKey(one)}:${place.tab}`}
            item={one}
            firstTab={place.tab}
            {...goes}
          />
        ) : null}
        {place.at === "new" ? (
          <NewPage
            key={refKey(place.ref)}
            place={place}
            onRename={(ref) => go({ ...place, ref })}
            {...goes}
          />
        ) : null}
      </div>
    </SavedHereContext.Provider>
  )
}

export function DefinitionsTab() {
  const gateway = useContext(DefinitionsContext)
  return gateway ? <Here gateway={gateway} /> : <ConnectNote />
}
