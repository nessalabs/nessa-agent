import {
  useCallback,
  useContext,
  useEffect,
  useLayoutEffect,
  useRef,
  useState,
} from "react"
import { ReadFailure } from "../../../teams/ui/read-failure"
import { useAnsweredTeamRead } from "../../../teams/ui/use-team-read"
import { ConnectNote } from "../../ui/connect-note"
import { SettingsPageChosen, useOwnHeader } from "../../ui/settings-controls"
import { LOCAL_GATEWAY_ID, useActiveWorkspace } from "../../../workspace"
import type { Place } from "../application/desk"
import type { DefinitionsGateway } from "../application/ports"
import { sameRef, refKey, type Ref } from "../model/definition"
import { everything } from "../model/listing"
import { usePageFocus } from "../../ui/use-page-focus"
import {
  DefinitionsContext,
  SavedHereContext,
  useDesk,
  useOnDesk,
  useSavedHere,
} from "./definitions-context"
import { DefinitionsList } from "./definitions-list"
import { FoundPage } from "./found-page"
import { NewPage, OnePage } from "./one-page"
import "./definitions.css"

const pageOf = (place: Exclude<Place, { at: "list" }>) =>
  place.at === "found" ? `found:${place.kind}` : `${place.at}:${refKey(place.ref)}`

function openerOf(left: string) {
  const [at, what] = [left.slice(0, left.indexOf(":")), left.slice(left.indexOf(":") + 1)]
  return at === "found"
    ? `[data-more="${what}"]`
    : `[data-definition="${what}"] .defs-open`
}

function Here({
  gateway,
  gatewayId,
}: {
  gateway: DefinitionsGateway
  gatewayId: string
}) {
  const [asked, setAsked] = useState(everything)
  const desk = useDesk(gatewayId)
  const { place } = useOnDesk(desk)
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
  const found = onComputer.kind === "read" ? onComputer.value : undefined
  const isList =
    place.at === "list" ||
    (place.at === "one" && !one) ||
    (place.at === "found" && (!found || saved.kind !== "read"))
  useOwnHeader(!isList)

  const go = (next: Place) => {
    const scroller = root.current?.closest(".settings-scroll")
    if (place.at === "list") leftAt.current = scroller?.scrollTop ?? 0
    desk.go(next)
  }
  useEffect(
    () => () => {
      if (!desk.read().work) desk.go({ at: "list" })
    },
    [desk, chosen],
  )
  useLayoutEffect(() => {
    root.current
      ?.closest(".settings-scroll")
      ?.scrollTo(0, place.at === "list" ? leftAt.current : 0)
  }, [place])
  usePageFocus(isList ? "" : pageOf(place), (left) =>
    isList ? openerOf(left) : undefined,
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
            onComputer={found}
            onLookAgain={lookAgain}
            unread={
              onComputer.kind === "failed" ||
              (onComputer.kind === "read" && onComputer.stale !== undefined)
            }
            onOpen={(item, tab) => go({ at: "one", ref: item, tab: tab ?? "text" })}
            onMake={(ref, look) => go({ at: "new", ref, look })}
            onFound={(kind) => go({ at: "found", kind })}
          />
        ) : null}
        {place.at === "found" && found && saved.kind === "read" ? (
          <FoundPage
            key={place.kind}
            kind={place.kind}
            found={found}
            onLookAgain={lookAgain}
            onList={goes.onList}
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
          <NewPage key={refKey(place.ref)} place={place} {...goes} />
        ) : null}
      </div>
    </SavedHereContext.Provider>
  )
}

export function DefinitionsTab() {
  const gatewayId = useActiveWorkspace()?.activeWorkspaceId ?? LOCAL_GATEWAY_ID
  const gateway = useContext(DefinitionsContext)?.(gatewayId)
  return gateway ? (
    <Here key={gatewayId} gateway={gateway} gatewayId={gatewayId} />
  ) : (
    <ConnectNote />
  )
}
