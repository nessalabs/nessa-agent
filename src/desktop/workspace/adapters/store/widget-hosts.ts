import { useMemo } from "react"
import type {
  EscapeStack,
  OpenPlace,
  WidgetCrumb,
  WidgetHost,
  WidgetRef,
} from "../../../widgets"
import { closePanelTab, openSession, openWidget, showContent } from "./commands"
import { useWorkspaceDispatch } from "./hooks"

const noStepBack = () => () => {}

export function useInlineWidgetHost(widget: WidgetRef, sessionId: string): WidgetHost {
  const dispatch = useWorkspaceDispatch()
  return useMemo(
    () => ({
      open: (place: OpenPlace) =>
        dispatch(openWidget({ widget, place, origin: sessionId })),
      close: () => {},
      openWidget: (other: WidgetRef, place: OpenPlace) =>
        dispatch(openWidget({ widget: other, place, origin: sessionId })),
      openSession: (other: string) => dispatch(openSession({ sessionId: other })),
      onEscape: noStepBack,
    }),
    [dispatch, widget, sessionId],
  )
}

export function usePanelWidgetHost(
  sessionId: string,
  widget: WidgetRef,
  origin: string | undefined,
  steps: EscapeStack,
  crumb?: (step: WidgetCrumb | null) => void,
): WidgetHost {
  const dispatch = useWorkspaceDispatch()
  return useMemo(
    () => ({
      open: (place: OpenPlace) => {
        if (place === "window") dispatch(openWidget({ widget, place }))
      },
      close: () => dispatch(closePanelTab({ sessionId, widget })),
      openWidget: (other: WidgetRef, place: OpenPlace) =>
        dispatch(openWidget({ widget: other, place, origin: origin ?? sessionId })),
      openSession: (other: string) => dispatch(openSession({ sessionId: other })),
      onEscape: steps.push,
      crumb,
    }),
    [dispatch, sessionId, widget, origin, steps, crumb],
  )
}

export function useWindowWidgetHost(
  widget: WidgetRef,
  origin: string | undefined,
  steps: EscapeStack,
  crumb?: (step: WidgetCrumb | null) => void,
): WidgetHost {
  const dispatch = useWorkspaceDispatch()
  return useMemo(
    () => ({
      open: (place: OpenPlace) => {
        if (place === "panel") dispatch(openWidget({ widget, place, origin }))
      },
      close: () => dispatch(showContent({ content: "panes" })),
      openWidget: (other: WidgetRef, place: OpenPlace) =>
        dispatch(openWidget({ widget: other, place, origin })),
      openSession: (other: string) => dispatch(openSession({ sessionId: other })),
      onEscape: steps.push,
      crumb,
    }),
    [dispatch, widget, origin, steps, crumb],
  )
}

export function useAccessoryOpen(
  sessionId: string,
): (widget: WidgetRef, place: OpenPlace) => void {
  const dispatch = useWorkspaceDispatch()
  return useMemo(
    () => (widget: WidgetRef, place: OpenPlace) =>
      dispatch(openWidget({ widget, place, origin: sessionId })),
    [dispatch, sessionId],
  )
}
