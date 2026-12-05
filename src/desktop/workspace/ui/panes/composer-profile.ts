import { useCallback, useEffect, useRef, useState } from "react"
import { openSettings } from "../../../settings"
import { useFeature } from "../../../app-mode"
import type { ComposerProfile } from "../../../ui/composer-profile-picker"
import {
  pickProfile,
  readChatProfiles,
  resendMessage,
} from "../../adapters/store/commands"
import { useWorkspaceDispatch, useWorkspaceSelector } from "../../adapters/store/hooks"
import { profileForNextTurn, teamChat } from "../../adapters/store/profile-commands"
import { selectFailedMessage } from "../../adapters/store/selectors"
import { entry } from "../../application/workspace-state"
import { isProfileRefusal } from "../../model/team-chat-profile"

type Asking =
  | { readonly kind: "browse" }
  | { readonly kind: "send" }
  | { readonly kind: "resend"; readonly messageId: string }

export function useComposerProfile(
  sessionId: string,
  send: () => void,
): ComposerProfile | undefined {
  const dispatch = useWorkspaceDispatch()
  const team = useWorkspaceSelector((state) => teamChat(state.workspace, sessionId))
  const read = useWorkspaceSelector((state) =>
    entry(state.workspace.chatProfiles, sessionId),
  )
  const shown = useWorkspaceSelector((state) =>
    profileForNextTurn(state.workspace, sessionId),
  )
  const refused = useWorkspaceSelector((state) => {
    const message = selectFailedMessage(state, sessionId)
    return message?.delivery?.state === "failed" &&
      isProfileRefusal(message.delivery.diagnostic?.code)
      ? message.id
      : undefined
  })
  const manage = useFeature("teams")
  const [asking, setAsking] = useState<Asking | undefined>()
  const sendRef = useRef(send)
  sendRef.current = send

  useEffect(() => {
    if (team) void dispatch(readChatProfiles(sessionId))
  }, [dispatch, sessionId, team])

  useEffect(() => {
    if (refused === undefined) return
    void dispatch(readChatProfiles(sessionId))
    setAsking({ kind: "resend", messageId: refused })
  }, [dispatch, sessionId, refused])

  const onOpenChange = useCallback(
    (open: boolean) => {
      if (open) {
        void dispatch(readChatProfiles(sessionId))
        setAsking((was) => was ?? { kind: "browse" })
      } else setAsking(undefined)
    },
    [dispatch, sessionId],
  )

  const onAsk = useCallback(() => {
    void dispatch(readChatProfiles(sessionId))
    setAsking({ kind: "send" })
  }, [dispatch, sessionId])

  const pendingRef = useRef(asking)
  pendingRef.current = asking

  const onPick = useCallback(
    (profileId: string) => {
      const pending = pendingRef.current
      dispatch(pickProfile({ sessionId, profileId }))
      setAsking(undefined)
      if (pending?.kind === "send") sendRef.current()
      if (pending?.kind === "resend")
        void dispatch(
          resendMessage({ sessionId, messageId: pending.messageId, initiator: "person" }),
        )
    },
    [dispatch, sessionId],
  )

  if (!team) return undefined
  return {
    profiles: read?.kind === "read" ? read.value.profiles : read?.kind,
    shown,
    open: asking !== undefined,
    onOpenChange,
    onAsk,
    onPick,
    ...(manage ? { onManage: () => openSettings("teams") } : {}),
  }
}
