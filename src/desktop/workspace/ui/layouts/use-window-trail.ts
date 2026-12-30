import {
  useCallback,
  useLayoutEffect,
  useMemo,
  useReducer,
  useRef,
  type Reducer,
} from "react"
import type { DesktopState } from "../../../store"
import { useWorkspaceSelector, useWorkspaceStore } from "../../adapters/store/hooks"
import {
  samePlace,
  type PlaceInFront,
  type WindowPlace,
} from "../../adapters/store/window-places"
import { pageOpening, pageStanding, type PageOpening } from "../../model/sidebar-view"
import {
  emptyTrail,
  nextTrail,
  reach,
  type PlaceStanding,
  type TrailDirection,
  type TrailEvent,
  type WindowTrail,
} from "../../model/window-trail"
import { useMountedAppIds, type SidebarView } from "../chrome/sidebar-view"

export interface TrailControls {
  readonly canGoBack: boolean
  readonly canGoForward: boolean
  readonly go: (direction: TrailDirection) => void
}

type Place = WindowPlace | PageOpening

const stillDrawn = (state: DesktopState, place: Place) =>
  "beside" in place && place.beside?.(state) === true

const step: Reducer<WindowTrail<Place>, TrailEvent<Place>> = (trail, event) =>
  nextTrail(trail, event)

export function useWindowTrail(
  placeInFront: PlaceInFront,
  { state: view, dispatch: showPage }: SidebarView,
): TrailControls {
  const store = useWorkspaceStore()
  const mountedAppIds = useMountedAppIds()
  const [trail, send] = useReducer(step, emptyTrail)
  const beneath = useWorkspaceSelector(placeInFront, samePlace)
  const page = useMemo(() => pageOpening(view), [view])

  const standingIn = useCallback(
    (state: DesktopState) => {
      const front = page ?? placeInFront(state)
      return (place: Place): PlaceStanding => {
        if (place.key === front?.key) return "here"
        if ("event" in place) return pageStanding(place, mountedAppIds)
        const standing = place.standing(state)
        return page && standing === "here" ? "away" : standing
      }
    },
    [mountedAppIds, page, placeInFront],
  )

  useLayoutEffect(() => {
    const state = store.getState()
    const current = trail.steps[trail.at]
    send({
      type: "settled",
      place: page ?? placeInFront(state),
      beside:
        current !== undefined &&
        (standingIn(state)(current) === "here" || (!page && stillDrawn(state, current))),
    })
  }, [store, trail, beneath, page, placeInFront, standingIn])

  const canGoBack = useWorkspaceSelector(
    (state) => reach(trail, "back", standingIn(state)) !== null,
  )
  const canGoForward = useWorkspaceSelector(
    (state) => reach(trail, "forward", standingIn(state)) !== null,
  )
  const latest = useRef({ trail, standingIn })
  useLayoutEffect(() => {
    latest.current = { trail, standingIn }
  }, [trail, standingIn])
  const go = useCallback(
    (direction: TrailDirection) => {
      const { trail, standingIn } = latest.current
      const to = reach(trail, direction, standingIn(store.getState()))
      if (to === null) return
      const place = trail.steps[to]
      send({ type: "went", to })
      if ("event" in place) return showPage(place.event)
      showPage({ type: "workspaceMoved" })
      place.show(store.dispatch)
    },
    [showPage, store],
  )
  return useMemo(() => ({ canGoBack, canGoForward, go }), [canGoBack, canGoForward, go])
}
