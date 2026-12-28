import { useCallback, useLayoutEffect, useRef } from "react"
import { useRaiseFailure, useResolveFailure, type ToastAction } from "../../../toasts"
import { newTerminal, terminalTargetChannel } from "../../adapters/store/commands"
import { useWorkspaceDispatch, useWorkspaceStore } from "../../adapters/store/hooks"
import { selectChannel } from "../../adapters/store/selectors"
import { isDefaultChannel } from "../../application/workspace-state"
import {
  terminalOpenFailureKey,
  terminalOpenFailureNextStep,
  terminalOpenFailureNote,
  terminalOpenFailures,
  type TerminalOpenFailure,
} from "../../model/terminal"
import {
  useWorkspaceFrame,
  type OpenTerminalOptions,
  type WorkspaceFrame,
} from "../workspace-frame"

export type { OpenTerminalOptions }

function nextStepAction(
  reason: TerminalOpenFailure,
  context: {
    readonly channelId: string | undefined
    readonly hasChannel: boolean
    readonly frame: WorkspaceFrame
    readonly retry: () => void
  },
): ToastAction | undefined {
  const step = terminalOpenFailureNextStep[reason]
  switch (step) {
    case "channel-settings": {
      if (!context.channelId || !context.hasChannel) return undefined
      const targetChannelId = context.channelId
      return {
        label: "Project settings",
        run: () =>
          context.frame.openChannelSettings(targetChannelId, { page: "general" }),
      }
    }
    case "terminal-list":
      return {
        label: "Show terminals",
        run: () => context.frame.showTerminals(context.channelId),
      }
    case "retry":
      return {
        label: "Try again",
        run: context.retry,
      }
    case null:
      return undefined
  }
}

export function resolveTerminalOpenFailures(resolve: (key: string) => void): void {
  for (const reason of terminalOpenFailures) resolve(terminalOpenFailureKey(reason))
}

function useTerminalOpener(
  frame: WorkspaceFrame,
  scopedToMount: boolean,
  defaultChannel?: () => string | undefined,
): (options?: OpenTerminalOptions) => void {
  const dispatch = useWorkspaceDispatch()
  const store = useWorkspaceStore()
  const raise = useRaiseFailure()
  const resolve = useResolveFailure()
  const attempt = useRef(0)
  const mounted = useRef(true)
  const latestDefaultChannel = useRef(defaultChannel)
  latestDefaultChannel.current = defaultChannel
  useLayoutEffect(() => {
    mounted.current = true
    return () => {
      mounted.current = false
      if (scopedToMount) attempt.current += 1
    }
  }, [scopedToMount])
  const open = useCallback(
    (options: OpenTerminalOptions = {}) => {
      const mine = (attempt.current += 1)
      const active = () => attempt.current === mine && (!scopedToMount || mounted.current)
      const current = () => active() && (options.isCurrent?.() ?? true)
      const preferredChannel = options.channelId ?? latestDefaultChannel.current?.()
      const channelId = terminalTargetChannel(
        store.getState().workspace,
        preferredChannel,
      )
      const retryOptions: OpenTerminalOptions = {
        ...(channelId ? { channelId } : {}),
        ...(options.beside !== undefined ? { beside: options.beside } : {}),
        ...(options.target !== undefined ? { target: options.target } : {}),
      }
      void dispatch(
        newTerminal({
          ...(channelId ? { channelId } : {}),
          beside: options.beside,
          target: options.target,
          isCurrent: current,
          show: options.show,
        }),
      )
        .then(
          (terminalId) => {
            if (terminalId === undefined || !active()) return
            resolveTerminalOpenFailures(resolve)
          },
          (error: unknown) => {
            if (!current()) return
            const note = terminalOpenFailureNote(error)
            const hasChannel =
              channelId !== undefined &&
              !isDefaultChannel(channelId) &&
              selectChannel(store.getState(), channelId) !== undefined
            const action = nextStepAction(note.reason, {
              channelId,
              hasChannel,
              frame,
              retry: () => open(retryOptions),
            })
            raise({
              key: note.key,
              title: note.title,
              body: note.body,
              ...(action ? { action } : {}),
            })
          },
        )
        .finally(() => {
          options.onSettled?.()
        })
    },
    [dispatch, frame, raise, resolve, scopedToMount, store],
  )
  return open
}

export function useWindowOpenTerminal(
  frame: WorkspaceFrame,
  defaultChannel?: () => string | undefined,
): (options?: OpenTerminalOptions) => void {
  return useTerminalOpener(frame, true, defaultChannel)
}

export function useOpenTerminal(
  frameOverride?: WorkspaceFrame,
): (options?: OpenTerminalOptions) => void {
  const contextFrame = useWorkspaceFrame()
  const frame = frameOverride ?? contextFrame
  const fallback = useTerminalOpener(frame, false)
  return frame.openTerminal ?? fallback
}
