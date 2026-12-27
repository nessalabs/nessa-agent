import { useMemo, type ReactNode } from "react"
import { useWidgetPlugin } from "../adapters/react/registry-context"
import { appWidgetState, useAppCall } from "../app/ui/use-app-call"
import type { WidgetRef } from "../model/widget-ref"
import type { OfferedPlaces, WidgetAnswer } from "../model/widget-state"
import type { AppWidgetPlugin, NativeWidgetPlugin, WidgetPlugin } from "./plugin"

type Draw = (answer: WidgetAnswer, plugin: WidgetPlugin | undefined) => ReactNode

const unregistered: WidgetAnswer = { registered: false }

const keys = new WeakMap<WidgetPlugin, number>()
let nextKey = 0
function keyOf(plugin: WidgetPlugin): number {
  let key = keys.get(plugin)
  if (key === undefined) keys.set(plugin, (key = nextKey++))
  return key
}

export function WidgetAnswerOf({
  widget,
  children,
}: {
  widget: WidgetRef
  children: Draw
}) {
  const plugin = useWidgetPlugin(widget.plugin)
  if (!plugin) return children(unregistered, undefined)
  if (plugin.kind === "app")
    return (
      <AppAnswer key={keyOf(plugin)} plugin={plugin} id={widget.id} draw={children} />
    )
  return (
    <NativeAnswer key={keyOf(plugin)} plugin={plugin} id={widget.id} draw={children} />
  )
}

function NativeAnswer({
  plugin,
  id,
  draw,
}: {
  plugin: NativeWidgetPlugin
  id: string
  draw: Draw
}) {
  const state = plugin.useWidget(id)
  const answer = useMemo<WidgetAnswer>(
    () => ({ registered: true, name: plugin.name, state }),
    [plugin.name, state],
  )
  return draw(answer, plugin)
}

function AppAnswer({
  plugin,
  id,
  draw,
}: {
  plugin: AppWidgetPlugin
  id: string
  draw: Draw
}) {
  const call = useAppCall(plugin, id)
  const answer = useMemo<WidgetAnswer>(
    () => ({ registered: true, name: plugin.name, state: appWidgetState(call) }),
    [plugin.name, call],
  )
  return draw(answer, plugin)
}

const noPlaces: OfferedPlaces = { inline: false, window: false }
const appPlaces: OfferedPlaces = { inline: true, window: false }

export function offeredBy(plugin: WidgetPlugin | undefined): OfferedPlaces {
  if (plugin === undefined) return noPlaces
  if (plugin.kind === "app") return appPlaces
  return { inline: Boolean(plugin.views.inline), window: Boolean(plugin.views.window) }
}
