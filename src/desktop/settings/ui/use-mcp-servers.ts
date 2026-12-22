import { useCallback, useContext, useEffect, useReducer, useRef } from "react"
import type { McpServersGateway } from "../adapters/mcp-servers-gateway"
import {
  initialMcpServersState,
  listStanding,
  mcpServersReducer,
  type ListStanding,
  type McpServersEvent,
  type McpServersState,
  type ServerPlace,
} from "../model/mcp-servers"
import type { DesktopIconRole } from "../../ui/icons"
import { McpServersContext } from "./settings-wiring"

export const serverIcons: Readonly<Record<ServerPlace, DesktopIconRole>> = {
  managed: "connections",
  remote: "site",
  local: "terminal",
}

export type McpServersDispatch = (event: McpServersEvent) => void

interface Held {
  readonly gateway: McpServersGateway | undefined
  readonly state: McpServersState | undefined
}

interface Sent {
  readonly gateway: McpServersGateway
  readonly event: McpServersEvent
}

function heldReducer(held: Held, sent: Sent): Held {
  const state =
    sent.gateway === held.gateway && held.state
      ? held.state
      : initialMcpServersState(sent.gateway.limits)
  return { gateway: sent.gateway, state: mcpServersReducer(state, sent.event) }
}

function heldOf(gateway: McpServersGateway | undefined): Held {
  return { gateway, state: gateway && initialMcpServersState(gateway.limits) }
}

function useRequests(
  gateway: McpServersGateway | undefined,
  state: McpServersState | undefined,
  dispatch: McpServersDispatch,
) {
  const sent = useRef<{ gateway?: McpServersGateway; seq: number }>({ seq: 0 })
  const inspected = useRef<{ gateway?: McpServersGateway; seq: number }>({ seq: 0 })
  const pending = state?.pending ?? null
  useEffect(() => {
    if (!gateway || !pending) return
    if (sent.current.gateway === gateway && sent.current.seq === pending.seq) return
    sent.current = { gateway, seq: pending.seq }
    const answer =
      pending.kind === "list"
        ? gateway.list()
        : pending.kind === "save"
          ? gateway.save(pending.request)
          : pending.kind === "remove"
            ? gateway.remove(pending.request)
            : pending.kind === "authorize"
              ? gateway.authorize(pending.id, pending.revision)
              : gateway.revoke(pending.id, pending.revision)
    void answer.then((outcome) =>
      dispatch({ type: "answered", seq: pending.seq, outcome }),
    )
  }, [gateway, pending, dispatch])
  const running = state?.inspection?.phase === "running" ? state.inspection : undefined
  useEffect(() => {
    if (!gateway || !running) return
    if (inspected.current.gateway === gateway && inspected.current.seq === running.seq)
      return
    inspected.current = { gateway, seq: running.seq }
    void gateway
      .inspect(running.name)
      .then((outcome) => dispatch({ type: "inspected", seq: running.seq, outcome }))
  }, [gateway, running, dispatch])
}

export function useMcpServers(gateway: McpServersGateway): {
  readonly state: McpServersState
  readonly dispatch: McpServersDispatch
}
export function useMcpServers(gateway: McpServersGateway | undefined): {
  readonly state: McpServersState | undefined
  readonly dispatch: McpServersDispatch
}
export function useMcpServers(gateway: McpServersGateway | undefined) {
  const [held, send] = useReducer(heldReducer, gateway, heldOf)
  const live = useRef(gateway)
  useEffect(() => {
    live.current = gateway
  }, [gateway])
  const dispatch = useCallback(
    (event: McpServersEvent) => {
      if (gateway && live.current === gateway) send({ gateway, event })
    },
    [gateway],
  )
  useEffect(() => (gateway ? gateway.follow(dispatch) : undefined), [gateway, dispatch])
  const state =
    held.gateway === gateway
      ? held.state
      : gateway && initialMcpServersState(gateway.limits)
  useRequests(gateway, state, dispatch)
  return { state, dispatch }
}

export function useMcpServerList(): { readonly kind: "absent" } | ListStanding {
  const { gateway } = useContext(McpServersContext)
  const { state } = useMcpServers(gateway)
  return state ? listStanding(state) : { kind: "absent" }
}
