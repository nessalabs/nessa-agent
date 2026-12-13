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
  NessaCloudHooksError,
  type NessaCloudDeadLetter,
  type NessaCloudHookCreateParams,
  type NessaCloudHookCreateResult,
  type NessaCloudHookSummary,
  type NessaCloudHooksListResult,
  type NessaCloudHooksQuotaResult,
} from "@nessa/client"
import { useClipboardWrite } from "../../../conversation"
import { useVaultSettled, useVaultUnlock } from "../../../vault"
import type { DesktopStore } from "../../store"
import { LOCAL_GATEWAY_ID, parseQualifiedId } from "../../workspace"
import { IconButton } from "../../ui/icon-button"
import { DesktopIcon } from "../../ui/icons"
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuTrigger,
  MenuItem,
  MenuSeparator,
} from "../../ui/menu"
import {
  deadLetterReasonText,
  formatQuotaSummary,
  githubAppConnectUrl,
  nessaCloudHooksErrorText,
  webhookProviderLabel,
  webhookStreamLabel,
  type NessaCloudWebhooksGateway,
} from "../adapters/nessa-cloud-webhooks-gateway"
import { useNessaCloudConnection } from "./nessa-cloud-row"
import { NessaCloudSignInDialog } from "./nessa-cloud-sign-in-dialog"
import { Group, ItemRow, RowAction } from "./settings-controls"
import { NessaCloudWebhooksContext } from "./settings-wiring"
import {
  WebhookCreateDialog,
  type WebhookConversationChoice,
} from "./webhook-create-dialog"
import "./webhooks-tab.css"

type WorkspaceSessions = ReturnType<DesktopStore["getState"]>["workspace"]["sessions"]
const emptySessions: WorkspaceSessions = {}
const noopUnsubscribe = () => () => {}

function keepEscape(event: KeyboardEvent) {
  if (event.key === "Escape") event.stopPropagation()
}

function useOptionalLocalConversations(): readonly WebhookConversationChoice[] {
  const store = (useContext(ReactReduxContext)?.store as DesktopStore | undefined) ?? null
  const sessions = useSyncExternalStore(store ? store.subscribe : noopUnsubscribe, () =>
    store ? store.getState().workspace.sessions : emptySessions,
  )
  return useMemo(() => {
    const items: WebhookConversationChoice[] = []
    for (const [qualifiedId, session] of Object.entries(sessions)) {
      const { gatewayId, rawId } = parseQualifiedId(qualifiedId)
      if (gatewayId !== LOCAL_GATEWAY_ID) continue
      const title = session.title.trim() || `Conversation ${rawId.slice(0, 8)}`
      items.push({ id: rawId, title })
    }
    return items
  }, [sessions])
}

export function WebhooksTab() {
  const gateway = useContext(NessaCloudWebhooksContext)
  const writeClipboard = useClipboardWrite()
  const ensure = useVaultUnlock()
  const settled = useVaultSettled()
  const conversations = useOptionalLocalConversations()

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
  const [quota, setQuota] = useState<NessaCloudHooksQuotaResult>()
  const [deadLetters, setDeadLetters] = useState<readonly NessaCloudDeadLetter[]>([])
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState("")
  const [dialogError, setDialogError] = useState("")
  const [createOpen, setCreateOpen] = useState(false)
  const [createInitialProvider, setCreateInitialProvider] =
    useState<NessaCloudHookProvider>(NessaCloudHookProvider.Github)
  const [createdResult, setCreatedResult] = useState<NessaCloudHookCreateResult>()
  const [confirmRevoke, setConfirmRevoke] = useState<NessaCloudHookSummary>()
  const [copiedHookId, setCopiedHookId] = useState("")

  const cloud = useNessaCloudConnection()
  const activeCloudGatewayRef = useRef(cloud.gateway)
  activeCloudGatewayRef.current = cloud.gateway

  useEffect(() => {
    mounted.current = true
    return () => {
      mounted.current = false
    }
  }, [])

  useEffect(() => {
    if (prevGatewayRef.current === gateway) return
    prevGatewayRef.current = gateway
    actions.current += 1
    openAttempts.current += 1
    copyAttempts.current += 1
    acting.current = false
    reading.current = false
    setBusy(false)
    setListResult(undefined)
    setQuota(undefined)
    setDeadLetters([])
    setError("")
    setDialogError("")
    setCreateOpen(false)
    setCreatedResult(undefined)
    setConfirmRevoke(undefined)
    setCopiedHookId("")
  }, [gateway])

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
            setListResult(listed)
            setQuota(undefined)
            setDeadLetters([])
            return
          }
          const [nextQuota, nextDeadLetters] = await Promise.all([
            gateway.quota().catch(() => undefined),
            gateway.deadLetters().catch(() => ({ items: [] })),
          ])
          if (!current || revision !== reads.current) return
          reading.current = false
          setListResult(listed)
          setQuota(nextQuota)
          setDeadLetters(nextDeadLetters.items)
        })
        .catch(() => {
          if (!current || revision !== reads.current) return
          reading.current = false
          setError("Encrypted webhook status could not be read.")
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
  }, [gateway, settled])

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
        <p>Connect to a gateway to manage encrypted incoming webhooks.</p>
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
    setError("")
    if (targetError === "dialog") setDialogError("")
    try {
      if (!(await ensure())) return
      if (!isCurrent()) return
      await work(startedGateway, isCurrent)
    } catch (cause) {
      if (!isCurrent()) return
      const refusal = cause instanceof NessaCloudHooksError ? cause.refusal : undefined
      const text = nessaCloudHooksErrorText(refusal, fallback)
      if (targetError === "dialog") setDialogError(text)
      else setError(text)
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
    setDialogError("")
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

  const handleCreate = (params: NessaCloudHookCreateParams) =>
    act(
      async (active, isCurrent) => {
        const created = await active.create(params)
        if (!isCurrent()) return
        setCreatedResult(created)
        setListResult((prev) =>
          prev
            ? {
                ...prev,
                hooks: [
                  created.hook,
                  ...prev.hooks.filter((item) => item.hookId !== created.hook.hookId),
                ],
              }
            : undefined,
        )
        const [listed, nextQuota] = await Promise.all([
          active.list().catch(() => undefined),
          active.quota().catch(() => undefined),
        ])
        if (!isCurrent()) return
        if (listed) setListResult(listed)
        if (nextQuota) setQuota(nextQuota)
      },
      "Could not register encrypted webhook. Try again.",
      "dialog",
    )

  const handleRevoke = (hookId: string) =>
    act(async (active, isCurrent) => {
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
      const next = await active.dismissDeadLetter(id)
      if (!isCurrent()) return
      setDeadLetters(next.items)
    }, "Could not dismiss rejected delivery.")

  const existingGithubAppHook = listResult?.hooks.find(
    (hook) => hook.provider === NessaCloudHookProvider.GithubApp,
  )

  const handleConnectGithub = async () => {
    const startedCloudGateway = activeCloudGatewayRef.current
    if (!startedCloudGateway) {
      setError("Nessa Cloud browser connection is unavailable.")
      return
    }
    if (existingGithubAppHook) {
      startedCloudGateway.open(githubAppConnectUrl(existingGithubAppHook.url, true))
      return
    }
    const defaultConversation = conversations[0]
    if (!defaultConversation) {
      await openCreateDialog(NessaCloudHookProvider.GithubApp)
      return
    }
    await act(async (active, isCurrent) => {
      const created = await active.create({
        label: "GitHub App",
        provider: NessaCloudHookProvider.GithubApp,
        conversationId: defaultConversation.id,
      })
      if (!isCurrent()) return
      setListResult((prev) =>
        prev
          ? {
              ...prev,
              hooks: [
                created.hook,
                ...prev.hooks.filter((item) => item.hookId !== created.hook.hookId),
              ],
            }
          : undefined,
      )
      if (activeCloudGatewayRef.current === startedCloudGateway) {
        startedCloudGateway.open(githubAppConnectUrl(created.hook.url, false))
      }
      const [listed, nextQuota] = await Promise.all([
        active.list().catch(() => undefined),
        active.quota().catch(() => undefined),
      ])
      if (!isCurrent()) return
      if (listed) setListResult(listed)
      if (nextQuota) setQuota(nextQuota)
    }, "Could not start GitHub App connection. Try again.")
  }

  const state = listResult?.state
  const conversationName = (conversationId: string) => {
    const found = conversations.find((item) => item.id === conversationId)
    return found ? found.title : `Conversation ${conversationId.slice(0, 8)}`
  }

  return (
    <div data-setting="webhooks" data-webhooks={state ?? "loading"}>
      {state === "locked" ? (
        <Group
          title="Encrypted webhooks"
          note={error || "Unlock Nessa to view or create incoming webhooks."}
        >
          <ItemRow
            label="Nessa is locked"
            detail="Webhook keys and signing secrets stay encrypted in your local vault."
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
          <Group
            title="Encrypted webhooks"
            note={
              error ||
              "Nessa remains usable locally without Nessa Cloud. Sign in for free to receive external webhook events without opening inbound ports."
            }
          >
            <ItemRow
              label="Nessa Cloud sign-in required"
              detail="Events are sealed with HPKE to your gateway's X25519 key before queuing."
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
            onChooseProvider={cloud.signIn}
            onReopenBrowser={cloud.reopen}
            onCancelSignIn={cloud.cancelSignIn}
          />
        </>
      ) : (
        <>
          <Group
            title="Encrypted webhooks"
            note={
              error ||
              (quota
                ? `${formatQuotaSummary(quota)} · ${webhookStreamLabel(listResult?.streamState ?? "idle")}`
                : listResult
                  ? webhookStreamLabel(listResult.streamState)
                  : undefined)
            }
          >
            <ItemRow
              label="GitHub App"
              detail={
                existingGithubAppHook
                  ? "Connected via Nessa Cloud · routes CI failures to linked PRs and issues automatically."
                  : "Connect once to route CI failures, PR reviews, and issue updates without copying URLs."
              }
              control={
                <RowAction
                  disabled={
                    busy || listResult === undefined || cloud.gateway === undefined
                  }
                  data-webhooks="connect-github"
                  onClick={() => void handleConnectGithub()}
                >
                  {existingGithubAppHook ? "Configure on GitHub…" : "Connect GitHub…"}
                </RowAction>
              }
            />
            <ItemRow
              label="Incoming webhook endpoints"
              detail="Sealed with RFC 9180 HPKE at the edge; HMAC signatures are verified locally on your gateway."
              control={
                <RowAction
                  disabled={busy || listResult === undefined}
                  data-webhooks="open-create"
                  onClick={() => void openCreateDialog()}
                >
                  Create webhook…
                </RowAction>
              }
            />
            {listResult?.hooks.map((hook) => (
              <ItemRow
                key={hook.hookId}
                data-webhook-row={hook.hookId}
                label={hook.label}
                detail={`${webhookProviderLabel(hook.provider)} → ${conversationName(hook.conversationId)} · ${hook.deliveredCount} delivered`}
                control={
                  <DropdownMenu modal={false}>
                    <DropdownMenuTrigger asChild>
                      <IconButton
                        icon="moreHorizontal"
                        label={`More for ${hook.label}`}
                        size="sm"
                        disabled={busy}
                        data-webhooks={`more-${hook.hookId}`}
                      />
                    </DropdownMenuTrigger>
                    <DropdownMenuContent align="end" data-webhooks-menu={hook.hookId}>
                      <MenuItem
                        disabled={busy}
                        data-webhooks={`copy-${hook.hookId}`}
                        onSelect={() => void copyHookUrl(hook)}
                      >
                        <DesktopIcon name="copy" />
                        {copiedHookId === hook.hookId ? "Copied URL" : "Copy URL"}
                      </MenuItem>
                      <MenuSeparator />
                      <MenuItem
                        variant="destructive"
                        disabled={busy}
                        data-webhooks={`revoke-${hook.hookId}`}
                        onSelect={() => setConfirmRevoke(hook)}
                      >
                        <DesktopIcon name="delete" />
                        Revoke…
                      </MenuItem>
                    </DropdownMenuContent>
                  </DropdownMenu>
                }
              />
            ))}
          </Group>

          {deadLetters.length > 0 ? (
            <Group
              title="Rejected deliveries"
              note="Deliveries rejected during local verification are acknowledged so they cannot block valid events."
            >
              {deadLetters.map((item) => (
                <ItemRow
                  key={item.id}
                  data-dead-letter-row={item.id}
                  label={`${item.hookLabel ?? item.hookId} · #${item.seq}`}
                  detail={deadLetterReasonText(item.reason)}
                  control={
                    <RowAction
                      disabled={busy}
                      data-webhooks={`dismiss-${item.id}`}
                      onClick={() => void handleDismissDeadLetter(item.id)}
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
                setDialogError("")
              }
            }}
            onCreate={handleCreate}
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
              description="External deliveries to this webhook URL will immediately stop and return 404 Not Found."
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
