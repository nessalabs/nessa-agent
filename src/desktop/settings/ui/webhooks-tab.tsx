import {
  useContext,
  useEffect,
  useMemo,
  useRef,
  useState,
  useSyncExternalStore,
  type KeyboardEvent,
} from "react"
import { Button } from "@nessa-ui/react/button"
import { Dialog } from "@nessa-ui/react/dialog"
import { ReactReduxContext } from "react-redux"
import {
  NessaCloudHookProvider,
  type NessaCloudDeadLetter,
  type WebhooksCreateParams,
  type NessaCloudHookSummary,
  type NessaCloudHooksListResult,
} from "@nessa/client/internal"
import { useClipboardWrite } from "../../../conversation"
import { useVaultSettled, useVaultUnlock } from "../../../vault"
import { ErrorCode } from "../../cloud"
import type { DesktopStore } from "../../store"
import { LOCAL_GATEWAY_ID, parseQualifiedId, useActiveWorkspace } from "../../workspace"
import { IconButton } from "../../ui/icon-button"
import { DesktopIcon } from "../../ui/icons"
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuTrigger,
  MenuItem,
  MenuSeparator,
  useAfterMenuCloses,
} from "../../ui/menu"
import {
  deadLetterDetail,
  deadLetterTitle,
  githubAppConnectUrl,
  nessaCloudHooksProblem,
  webhookPreset,
  webhookProviderLabel,
  webhookRoute,
  type NessaCloudWebhooksGateway,
} from "../adapters/nessa-cloud-webhooks-gateway"
import { noNessaCloudProblem } from "../adapters/nessa-cloud-gateway"
import { useNessaCloudConnection } from "./nessa-cloud-row"
import { NessaCloudSignInDialog } from "./nessa-cloud-sign-in-dialog"
import { Group, ItemRow, RowAction } from "./settings-controls"
import { NessaCloudWebhooksContext } from "./settings-wiring"
import {
  WebhookCreateDialog,
  type MadeWebhook,
  type WebhookConversationChoice,
} from "./webhook-create-dialog"
import "./webhooks-tab.css"

type WorkspaceSessions = ReturnType<DesktopStore["getState"]>["workspace"]["sessions"]
const emptySessions: WorkspaceSessions = {}
const noopUnsubscribe = () => () => {}

function keepEscape(event: KeyboardEvent) {
  if (event.key === "Escape") event.stopPropagation()
}

function useOptionalWorkspaceConversations(
  activeWorkspaceId: string,
): readonly WebhookConversationChoice[] {
  const store = (useContext(ReactReduxContext)?.store as DesktopStore | undefined) ?? null
  const sessions = useSyncExternalStore(store ? store.subscribe : noopUnsubscribe, () =>
    store ? store.getState().workspace.sessions : emptySessions,
  )
  return useMemo(() => {
    const items: WebhookConversationChoice[] = []
    for (const [qualifiedId, session] of Object.entries(sessions)) {
      const { gatewayId, rawId } = parseQualifiedId(qualifiedId)
      if (gatewayId !== activeWorkspaceId) continue
      const title = session.title.trim() || "Untitled chat"
      items.push({ id: rawId, title })
    }
    return items
  }, [sessions, activeWorkspaceId])
}

function WebhookMenu({
  hook,
  busy,
  isCopied,
  onCopy,
  onConfigure,
  onAskForSecret,
  onRevoke,
}: {
  hook: NessaCloudHookSummary
  busy: boolean
  isCopied: boolean
  onCopy: () => void
  onConfigure?: () => void
  onAskForSecret: () => void
  onRevoke: () => void
}) {
  const menu = useAfterMenuCloses()
  const more = useRef<HTMLButtonElement>(null)
  return (
    <DropdownMenu modal={false} onOpenChange={menu.onOpenChange}>
      <DropdownMenuTrigger asChild>
        <IconButton
          ref={more}
          icon="moreHorizontal"
          label={`More for ${hook.label}`}
          size="sm"
          disabled={busy}
          data-webhooks={`more-${hook.hookId}`}
        />
      </DropdownMenuTrigger>
      <DropdownMenuContent
        align="end"
        data-webhooks-menu={hook.hookId}
        onCloseAutoFocus={menu.onCloseAutoFocus}
      >
        {onConfigure ? (
          <MenuItem
            disabled={busy}
            data-webhooks={`configure-${hook.hookId}`}
            onSelect={onConfigure}
          >
            <DesktopIcon name="openInBrowser" />
            Configure on GitHub
          </MenuItem>
        ) : null}
        <MenuItem disabled={busy} data-webhooks={`copy-${hook.hookId}`} onSelect={onCopy}>
          <DesktopIcon name="copy" />
          {isCopied ? "Copied URL" : "Copy URL"}
        </MenuItem>
        {webhookPreset(hook.provider).secretIsFrom ? (
          <MenuItem
            disabled={busy}
            data-webhooks={`secret-${hook.hookId}`}
            onSelect={menu.choose(() => {
              more.current?.focus()
              onAskForSecret()
            })}
          >
            <DesktopIcon name="access" />
            {hook.needsSigningSecret ? "Add signing secret…" : "Change signing secret…"}
          </MenuItem>
        ) : null}
        <MenuSeparator />
        <MenuItem
          variant="destructive"
          disabled={busy}
          data-webhooks={`revoke-${hook.hookId}`}
          onSelect={onRevoke}
        >
          <DesktopIcon name="delete" />
          Revoke…
        </MenuItem>
      </DropdownMenuContent>
    </DropdownMenu>
  )
}

export function WebhooksTab() {
  const gateway = useContext(NessaCloudWebhooksContext)
  const activeWorkspace = useActiveWorkspace()
  const activeWorkspaceId = activeWorkspace?.activeWorkspaceId ?? LOCAL_GATEWAY_ID
  const writeClipboard = useClipboardWrite()
  const ensure = useVaultUnlock()
  const settled = useVaultSettled()
  const conversations = useOptionalWorkspaceConversations(activeWorkspaceId)

  const reads = useRef(0)
  const actions = useRef(0)
  const openAttempts = useRef(0)
  const copyAttempts = useRef(0)
  const acting = useRef(false)
  const reading = useRef(false)
  const mounted = useRef(true)
  const prevGatewayRef = useRef(gateway)
  const activeGatewayRef = useRef(gateway)
  activeGatewayRef.current = gateway
  const refreshRef = useRef<() => void>(() => undefined)

  const [listResult, setListResult] = useState<NessaCloudHooksListResult>()
  const [deadLetters, setDeadLetters] = useState<readonly NessaCloudDeadLetter[]>([])
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState(noNessaCloudProblem)
  const [readError, setReadError] = useState(noNessaCloudProblem)
  const [dialogError, setDialogError] = useState(noNessaCloudProblem)
  const [createOpen, setCreateOpen] = useState(false)
  const [createInitialProvider, setCreateInitialProvider] =
    useState<NessaCloudHookProvider>(NessaCloudHookProvider.Github)
  const [createdResult, setCreatedResult] = useState<MadeWebhook>()
  const [confirmRevoke, setConfirmRevoke] = useState<NessaCloudHookSummary>()
  const [copiedHookId, setCopiedHookId] = useState("")
  const page = useRef<HTMLDivElement>(null)
  const pressed = useRef<string>(undefined)

  useEffect(() => {
    if (busy || confirmRevoke || pressed.current === undefined) return
    const choices = [pressed.current, "open-create"]
    pressed.current = undefined
    const settled = setTimeout(() => {
      if (document.activeElement !== document.body) return
      const buttons = choices.map((name) =>
        page.current?.querySelector<HTMLButtonElement>(`[data-webhooks="${name}"]`),
      )
      buttons.find((button) => button)?.focus()
    })
    return () => clearTimeout(settled)
  }, [busy, confirmRevoke])

  const cloud = useNessaCloudConnection()
  const activeCloudGatewayRef = useRef(cloud.gateway)
  activeCloudGatewayRef.current = cloud.gateway

  useEffect(() => {
    mounted.current = true
    return () => {
      mounted.current = false
    }
  }, [])

  const prevWorkspaceRef = useRef(activeWorkspaceId)

  useEffect(() => {
    if (
      prevGatewayRef.current === gateway &&
      prevWorkspaceRef.current === activeWorkspaceId
    )
      return
    prevGatewayRef.current = gateway
    prevWorkspaceRef.current = activeWorkspaceId
    actions.current += 1
    openAttempts.current += 1
    copyAttempts.current += 1
    acting.current = false
    reading.current = false
    setBusy(false)
    setListResult(undefined)
    setDeadLetters([])
    setError(noNessaCloudProblem)
    setReadError(noNessaCloudProblem)
    setDialogError(noNessaCloudProblem)
    setCreateOpen(false)
    setCreatedResult(undefined)
    setConfirmRevoke(undefined)
    setCopiedHookId("")
  }, [gateway, activeWorkspaceId])

  useEffect(() => {
    if (!gateway) {
      refreshRef.current = () => undefined
      return
    }
    let current = true
    refreshRef.current = () => {
      if (acting.current || reading.current) return
      reading.current = true
      const revision = ++reads.current
      void gateway
        .list()
        .then(async (listed) => {
          if (!current || revision !== reads.current) return
          if (listed.state !== "connected") {
            reading.current = false
            setReadError(noNessaCloudProblem)
            setListResult(listed)
            setDeadLetters([])
            return
          }
          const nextDeadLetters = await gateway.deadLetters().catch(() => ({ items: [] }))
          if (!current || revision !== reads.current) return
          reading.current = false
          setReadError(noNessaCloudProblem)
          setListResult(listed)
          setDeadLetters(nextDeadLetters.items)
        })
        .catch((cause: unknown) => {
          if (!current || revision !== reads.current) return
          reading.current = false
          setReadError(nessaCloudHooksProblem(cause, "Webhooks could not be read."))
        })
    }
    reads.current += 1
    reading.current = false
    refreshRef.current()
    return () => {
      current = false
      reading.current = false
      refreshRef.current = () => undefined
    }
  }, [gateway, settled, activeWorkspaceId])

  useEffect(() => {
    if (cloud.status?.state === "connected" && listResult?.state !== "connected") {
      reads.current += 1
      reading.current = false
      refreshRef.current()
    }
  }, [cloud.status?.state, listResult?.state])

  if (!gateway) {
    return (
      <div className="settings-empty" data-webhooks="offline">
        <DesktopIcon name="connections" />
        <p>Connect a gateway to manage webhooks.</p>
      </div>
    )
  }

  const act = async (
    work: (active: NessaCloudWebhooksGateway, isCurrent: () => boolean) => Promise<void>,
    fallback: string,
    targetError: "page" | "dialog" = "page",
  ) => {
    const startedGateway = gateway
    if (!startedGateway || acting.current) return
    const actionId = ++actions.current
    const isCurrent = () =>
      mounted.current &&
      activeGatewayRef.current === startedGateway &&
      actionId === actions.current
    acting.current = true
    reading.current = false
    reads.current += 1
    setBusy(true)
    setError(noNessaCloudProblem)
    setReadError(noNessaCloudProblem)
    if (targetError === "dialog") setDialogError(noNessaCloudProblem)
    try {
      if (!(await ensure())) return
      if (!isCurrent()) return
      await work(startedGateway, isCurrent)
    } catch (cause) {
      if (!isCurrent()) return
      const problem = nessaCloudHooksProblem(cause, fallback)
      if (targetError === "dialog") setDialogError(problem)
      else setError(problem)
    } finally {
      if (actionId === actions.current) {
        acting.current = false
        if (mounted.current && activeGatewayRef.current === startedGateway) {
          setBusy(false)
        }
      }
    }
  }

  const copyText = async (value: string) => {
    if (writeClipboard) {
      await writeClipboard(value)
    } else if (typeof navigator !== "undefined" && navigator.clipboard?.writeText) {
      await navigator.clipboard.writeText(value)
    }
  }

  const copyHookUrl = async (hook: NessaCloudHookSummary) => {
    const startedGateway = gateway
    const attempt = ++copyAttempts.current
    try {
      await copyText(hook.url)
      if (
        mounted.current &&
        activeGatewayRef.current === startedGateway &&
        attempt === copyAttempts.current
      ) {
        setCopiedHookId(hook.hookId)
      }
    } catch {
      return
    }
  }

  const openCreateDialog = async (
    initialProvider: NessaCloudHookProvider = NessaCloudHookProvider.Github,
  ) => {
    const startedGateway = gateway
    if (!startedGateway || acting.current) return
    const attempt = ++openAttempts.current
    setDialogError(noNessaCloudProblem)
    setCreatedResult(undefined)
    setCreateInitialProvider(initialProvider)
    if (!(await ensure())) return
    if (
      mounted.current &&
      activeGatewayRef.current === startedGateway &&
      attempt === openAttempts.current
    ) {
      setCreateOpen(true)
    }
  }

  const handleCreate = (params: WebhooksCreateParams) =>
    act(
      async (active, isCurrent) => {
        const created = await active.create(params)
        if (!isCurrent()) return
        setCreatedResult(created)
        setListResult((prev) =>
          prev
            ? {
                ...prev,
                items: [
                  created.hook,
                  ...prev.items.filter((item) => item.hookId !== created.hook.hookId),
                ],
              }
            : undefined,
        )
        const listed = await active.list().catch(() => undefined)
        if (!isCurrent()) return
        if (listed) setListResult(listed)
      },
      "Could not make the webhook. Try again.",
      "dialog",
    )

  const handleSetSecret = (hookId: string, signingSecret: string) =>
    act(
      async (active, isCurrent) => {
        const listed = await active.setSigningSecret(hookId, signingSecret)
        if (!isCurrent()) return
        setListResult(listed)
        setCreateOpen(false)
        setCreatedResult(undefined)
      },
      "Could not save the signing secret. Try again.",
      "dialog",
    )

  const askForSecret = (hook: NessaCloudHookSummary) => {
    setDialogError(noNessaCloudProblem)
    setCreatedResult({ hook })
    setCreateOpen(true)
  }

  const handleRevoke = (hookId: string) =>
    act(async (active, isCurrent) => {
      pressed.current = `more-${hookId}`
      try {
        const listed = await active.revoke(hookId)
        if (!isCurrent()) return
        setListResult(listed)
      } finally {
        if (isCurrent()) setConfirmRevoke(undefined)
      }
    }, "Could not revoke webhook. Try again.")

  const handleDismissDeadLetter = (id: string) =>
    act(async (active, isCurrent) => {
      pressed.current = `dismiss-${id}`
      const next = await active.dismissDeadLetter(id).catch(async (cause: unknown) => {
        const newest = await active.deadLetters().catch(() => undefined)
        if (newest && isCurrent()) setDeadLetters(newest.items)
        throw cause
      })
      if (!isCurrent()) return
      setDeadLetters(next.items)
    }, "Could not dismiss it. Try again.")

  const hasGithubApp = listResult?.items.some(
    (hook) => hook.provider === NessaCloudHookProvider.GithubApp,
  )

  const handleConnectGithub = async () => {
    const startedCloudGateway = activeCloudGatewayRef.current
    if (!startedCloudGateway) {
      setError({ text: "Nessa Cloud browser connection is unavailable." })
      return
    }
    const defaultConversation = conversations[0]
    if (!defaultConversation) {
      await openCreateDialog(NessaCloudHookProvider.GithubApp)
      return
    }
    await act(async (active, isCurrent) => {
      pressed.current = "connect-github"
      const created = await active.create({
        label: webhookProviderLabel(NessaCloudHookProvider.GithubApp),
        provider: NessaCloudHookProvider.GithubApp,
        sessionId: defaultConversation.id,
      })
      if (!isCurrent()) return
      pressed.current = `more-${created.hook.hookId}`
      setListResult((prev) =>
        prev
          ? {
              ...prev,
              items: [
                created.hook,
                ...prev.items.filter((item) => item.hookId !== created.hook.hookId),
              ],
            }
          : undefined,
      )
      if (activeCloudGatewayRef.current === startedCloudGateway) {
        startedCloudGateway.open(githubAppConnectUrl(created.hook.url))
      }
      const listed = await active.list().catch(() => undefined)
      if (!isCurrent()) return
      if (listed) setListResult(listed)
    }, "Could not start GitHub App connection. Try again.")
  }

  const state = listResult?.state
  const told = error.text ? error : readError
  const errorNote = told.text ? (
    <>
      <span className="webhooks-error" role="status">
        {told.text}
      </span>
      <ErrorCode runId={told.runId} />
    </>
  ) : undefined
  const conversationName = (conversationId: string) => {
    const found = conversations.find((item) => item.id === conversationId)
    return found ? found.title : "a chat that isn’t listed here"
  }

  return (
    <div ref={page} data-setting="webhooks" data-webhooks={state ?? "loading"}>
      {state === "locked" ? (
        <Group note={errorNote}>
          <ItemRow
            label="Nessa is locked"
            detail="Unlock to manage webhooks."
            control={
              <RowAction
                disabled={busy}
                data-webhooks="unlock"
                onClick={() => {
                  const startedGateway = gateway
                  void ensure().then((ok) => {
                    if (
                      ok &&
                      mounted.current &&
                      activeGatewayRef.current === startedGateway
                    ) {
                      refreshRef.current()
                    }
                  })
                }}
              >
                Unlock
              </RowAction>
            }
          />
        </Group>
      ) : state === "disconnected" ? (
        <>
          <Group note={errorNote}>
            <ItemRow
              label="Nessa Cloud sign-in required"
              detail="Sign in to receive external webhooks."
              control={
                <RowAction
                  disabled={cloud.busy}
                  data-webhooks="sign-in"
                  onClick={() => void cloud.openDialog()}
                >
                  Sign in…
                </RowAction>
              }
            />
          </Group>
          <NessaCloudSignInDialog
            open={cloud.dialogOpen}
            status={cloud.status}
            busy={cloud.busy}
            error={cloud.error}
            onOpenChange={(open) => {
              if (!open) cloud.closeDialog()
            }}
            onContinue={cloud.signIn}
            onReopenBrowser={cloud.reopen}
            onCancelSignIn={cloud.cancelSignIn}
          />
        </>
      ) : (
        <>
          <Group note={errorNote}>
            {hasGithubApp === false ? (
              <ItemRow
                label={webhookProviderLabel(NessaCloudHookProvider.GithubApp)}
                detail="Sends CI failures, PR reviews and issue updates to a chat."
                control={
                  <RowAction
                    disabled={
                      busy || listResult === undefined || cloud.gateway === undefined
                    }
                    data-webhooks="connect-github"
                    onClick={() => void handleConnectGithub()}
                  >
                    Connect GitHub…
                  </RowAction>
                }
              />
            ) : null}
            <ItemRow
              label="Incoming webhooks"
              control={
                listResult === undefined && readError.text ? (
                  <RowAction
                    data-webhooks="read-again"
                    onClick={() => refreshRef.current()}
                  >
                    Try again
                  </RowAction>
                ) : (
                  <RowAction
                    disabled={busy || listResult === undefined}
                    data-webhooks="open-create"
                    onClick={() => void openCreateDialog()}
                  >
                    Create webhook…
                  </RowAction>
                )
              }
            />
            {listResult?.items.map((hook) => (
              <ItemRow
                key={hook.hookId}
                data-webhook-row={hook.hookId}
                label={hook.label}
                detail={`${webhookRoute(hook, conversationName(hook.sessionId))} · ${hook.needsSigningSecret ? "needs its signing secret" : `${hook.deliveredCount} delivered`}`}
                control={
                  <WebhookMenu
                    hook={hook}
                    busy={busy}
                    isCopied={copiedHookId === hook.hookId}
                    onCopy={() => void copyHookUrl(hook)}
                    onConfigure={
                      hook.provider === NessaCloudHookProvider.GithubApp && cloud.gateway
                        ? () => cloud.gateway?.open(githubAppConnectUrl(hook.url))
                        : undefined
                    }
                    onAskForSecret={() => askForSecret(hook)}
                    onRevoke={() => setConfirmRevoke(hook)}
                  />
                }
              />
            ))}
          </Group>

          {deadLetters.length > 0 ? (
            <Group title="Webhooks that didn’t start a message">
              {deadLetters.map((item) => (
                <ItemRow
                  key={item.deadLetterId}
                  data-dead-letter-row={item.deadLetterId}
                  label={deadLetterTitle(item)}
                  detail={deadLetterDetail(
                    item,
                    item.sessionId === undefined
                      ? undefined
                      : conversationName(item.sessionId),
                  )}
                  control={
                    <RowAction
                      disabled={busy}
                      data-webhooks={`dismiss-${item.deadLetterId}`}
                      onClick={() => void handleDismissDeadLetter(item.deadLetterId)}
                    >
                      Dismiss
                    </RowAction>
                  }
                />
              ))}
            </Group>
          ) : null}

          <WebhookCreateDialog
            open={createOpen}
            initialProvider={createInitialProvider}
            conversations={conversations}
            busy={busy}
            error={dialogError}
            created={createdResult}
            onOpenChange={(open) => {
              setCreateOpen(open)
              if (!open) {
                setCreatedResult(undefined)
                setDialogError(noNessaCloudProblem)
              }
            }}
            onCreate={handleCreate}
            onSetSecret={handleSetSecret}
            onCopy={copyText}
          />

          {confirmRevoke ? (
            <Dialog
              open
              size="sm"
              showCloseButton={false}
              onKeyDown={keepEscape}
              data-webhooks="revoke-dialog"
              title={`Revoke ${confirmRevoke.label}?`}
              description="Deliveries to this URL stop right away."
              onOpenChange={(nextOpen) => {
                if (!nextOpen && !busy) setConfirmRevoke(undefined)
              }}
              footer={
                <>
                  <Button
                    type="button"
                    variant="outline"
                    disabled={busy}
                    data-webhooks="cancel-revoke"
                    onClick={() => setConfirmRevoke(undefined)}
                  >
                    Cancel
                  </Button>
                  <Button
                    type="button"
                    variant="destructive"
                    disabled={busy}
                    data-webhooks="confirm-revoke"
                    onClick={() => void handleRevoke(confirmRevoke.hookId)}
                  >
                    Revoke
                  </Button>
                </>
              }
            />
          ) : null}
        </>
      )}
    </div>
  )
}
