import {
  useContext,
  useEffect,
  useLayoutEffect,
  useMemo,
  useRef,
  useSyncExternalStore,
  type ReactNode,
} from "react"
import { useVaultUnlock } from "../../../vault"
import { setComposerText } from "../../workspace/adapters/store/commands"
import { teamChat } from "../../workspace/adapters/store/profile-commands"
import {
  useWorkspaceSelector,
  useWorkspaceStore,
} from "../../workspace/adapters/store/hooks"
import { selectComposerDraft } from "../../workspace/adapters/store/selectors"
import type { ComposerDraft } from "../../workspace/application/workspace-state"
import { LOCAL_GATEWAY_ID, parseQualifiedId } from "../../workspace/model/gateway-id"
import { SecretStepRun } from "../application/secret-step-run"
import type { ComposerNote } from "../../ui/composer"
import { chooseFirst } from "../model/secret-words"
import { closedStep } from "../model/secret-step"
import { SecretStepPanel } from "./secret-step-panel"
import { SecretsContext } from "./secrets-context"
import { VaultPicker } from "./vault-picker"

type SendDraft = (draft: ComposerDraft | undefined) => void

const quiet = () => () => {}
const closed = () => closedStep

export function useSecretStep({
  sessionId,
  draft,
  onSend,
}: {
  sessionId: string
  draft: ComposerDraft | undefined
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
  const here = parseQualifiedId(sessionId).gatewayId === LOCAL_GATEWAY_ID && !team
  const made = useMemo(() => {
    if (!gateway || !here) return undefined
    const live = () => selectComposerDraft(store.getState(), sessionId)
    const sends: { now: SendDraft | undefined } = { now: undefined }
    const run = new SecretStepRun({
      gateway,
      sessionId,
      unlock: () => unlock.current(),
      draftText: () => live()?.text ?? "",
      replaceDraft: (text) => void store.dispatch(setComposerText({ sessionId, text })),
      send: () => sends.now?.(live()),
    })
    return { run, sends }
  }, [gateway, here, sessionId, store])
  useLayoutEffect(() => {
    unlock.current = ensure
    if (made) made.sends.now = onSend
  })
  const step = useSyncExternalStore(
    made?.run.subscribe ?? quiet,
    made?.run.snapshot ?? closed,
  )
  const text = draft?.text ?? ""
  useEffect(() => made?.run.typed(text), [made, text])
  useEffect(() => made?.run.leave, [made])

  if (!onSend) return { onSend, panel: null }
  if (!made) return { onSend: () => onSend(draft), panel: null }
  return {
    onSend: made.run.press,
    note:
      step.at === "closed" || step.at === "picking"
        ? undefined
        : { tone: "neutral", text: chooseFirst },
    panel:
      step.at === "closed" ? null : step.at === "picking" ? (
        <VaultPicker step={step} tell={made.run.tell} />
      ) : (
        <SecretStepPanel step={step} tell={made.run.tell} />
      ),
  }
}
