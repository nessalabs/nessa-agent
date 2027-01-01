import { useCallback, useContext, useLayoutEffect, useRef, useState } from "react"
import { ReadFailure } from "../../../teams/ui/read-failure"
import { useAnsweredTeamRead } from "../../../teams/ui/use-team-read"
import { ConnectNote } from "../../ui/connect-note"
import { SettingsPageChosen, useOwnHeader } from "../../ui/settings-controls"
import type { DefinitionsGateway } from "../application/ports"
import { sameRef, refKey, type Ref } from "../model/definition"
import { everything } from "../model/listing"
import type { Look } from "../model/look"
import { DefinitionsContext, SavedHereContext, useSavedHere } from "./definitions-context"
import { DefinitionsList } from "./definitions-list"
import { NewPage, OnePage, type OneTab } from "./one-page"
import "./definitions.css"

type Place =
  | { readonly at: "list" }
  | { readonly at: "one"; readonly ref: Ref; readonly tab: OneTab }
  | { readonly at: "new"; readonly ref: Ref; readonly look: Look }

function Here({ gateway }: { gateway: DefinitionsGateway }) {
  const [asked, setAsked] = useState(everything)
  const [place, setPlace] = useState<Place>({ at: "list" })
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
  const here = useSavedHere(gateway, all, readAgain)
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
    setPlace({ at: "list" })
  }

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
        {saved.kind === "read" && isList ? (
          <DefinitionsList
            asked={asked}
            onAsk={setAsked}
            onComputer={onComputer.kind === "read" ? onComputer.value : undefined}
            onLookAgain={lookAgain}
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
          <NewPage key={refKey(place.ref)} made={place.ref} look={place.look} {...goes} />
        ) : null}
      </div>
    </SavedHereContext.Provider>
  )
}

export function DefinitionsTab() {
  const gateway = useContext(DefinitionsContext)
  return gateway ? <Here gateway={gateway} /> : <ConnectNote />
}
