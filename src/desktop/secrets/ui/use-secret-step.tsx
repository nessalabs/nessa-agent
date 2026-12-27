import {
  useContext,
  useEffect,
  useLayoutEffect,
  useMemo,
  useRef,
  useSyncExternalStore,
  type ReactNode,
} from "react"
import { SendFailure } from "../../../conversation"
import { useVaultUnlock } from "../../../vault"
import { setComposerText } from "../../workspace/adapters/store/commands"
import { teamChat } from "../../workspace/adapters/store/profile-commands"
import {
  useWorkspaceSelector,
  useWorkspaceStore,
} from "../../workspace/adapters/store/hooks"
import { selectComposerDraft } from "../../workspace/adapters/store/selectors"
import {
  chatGateway,
  type ComposerDraft,
} from "../../workspace/application/workspace-state"
import { LOCAL_GATEWAY_ID } from "../../workspace/model/gateway-id"
import { failureDetails } from "../../lazy/lazy-surface"
import { SecretStepDoor, type DoorView } from "../application/secret-step-door"
import type { ComposerNote } from "../../ui/composer"
import { secretStepCode } from "./secret-step-code"
import { SecretsContext } from "./secrets-context"

type SendDraft = (draft: ComposerDraft | undefined) => void

interface Attached {
  readonly id: string
  readonly comment?: string
}

const nothing: readonly Attached[] = []
const quiet = () => () => {}
const shut: DoorView = { kind: "shut" }
const shutView = () => shut

export function useSecretStep({
  sessionId,
  draft,
  attached = nothing,
  onSend,
}: {
  sessionId: string
  draft: ComposerDraft | undefined
  attached?: readonly Attached[]
  onSend: SendDraft | undefined
}): {
  readonly onSend: (() => void) | undefined
  readonly panel: ReactNode
  readonly note?: ComposerNote
} {
  const gateway = useContext(SecretsContext)
  const store = useWorkspaceStore()
  const ensure = useVaultUnlock()
  const team = useWorkspaceSelector((state) => teamChat(state.workspace, sessionId))
  const unlock = useRef(ensure)
  const isLocal = useWorkspaceSelector(
    (state) => chatGateway(state.workspace, sessionId) === LOCAL_GATEWAY_ID,
  )
  const here = isLocal && !team
  const made = useMemo(() => {
    if (!gateway || !here) return undefined
    const live = () => selectComposerDraft(store.getState(), sessionId)
    const sends: { now: SendDraft | undefined; attached: string } = {
      now: undefined,
      attached: "",
    }
    const going = () => `${live()?.revision} ${sends.attached}`
    const door = new SecretStepDoor(secretStepCode, {
      gateway,
      sessionId,
      unlock: () => unlock.current(),
      draftText: () => live()?.text ?? "",
      replaceDraft: (text) => void store.dispatch(setComposerText({ sessionId, text })),
      send: () => sends.now?.(live()),
      hold: () => {
        const held = going()
        return () => going() === held
      },
    })
    return { door, sends }
  }, [gateway, here, sessionId, store])
  useLayoutEffect(() => {
    unlock.current = ensure
    if (!made) return
    made.sends.now = onSend
    made.sends.attached = JSON.stringify(attached.map(({ id, comment }) => [id, comment]))
  })
  const view = useSyncExternalStore(
    made?.door.subscribe ?? quiet,
    made?.door.snapshot ?? shutView,
  )
  const text = draft?.text ?? ""
  useEffect(() => made?.door.typed(text), [made, text])
  useEffect(() => made?.door.leave, [made])

  if (!onSend) return { onSend, panel: null }
  if (!made) return { onSend: () => onSend(draft), panel: null }
  const { press, tell } = made.door
  if (view.kind === "failed")
    return {
      onSend: press,
      panel: (
        <SendFailure
          heading="Not sent"
          summary="Couldn’t check this message for keys. Copy your message, then reopen Nessa to try again."
          details={failureDetails(view.cause)}
        />
      ),
    }
  const parts = secretStepCode.loaded()
  if (view.kind === "shut" || view.step.at === "closed" || !parts)
    return { onSend: press, panel: null }
  const { step } = view
  if (step.at === "picking")
    return { onSend: press, panel: <parts.VaultPicker step={step} tell={tell} /> }
  return {
    onSend: press,
    note: { tone: "neutral", text: parts.chooseFirst },
    panel: <parts.SecretStepPanel step={step} tell={tell} />,
  }
}
