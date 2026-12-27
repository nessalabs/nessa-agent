import type { HostContext, WidgetPlace } from "../../model/widget-state"
import type { JsonObject } from "./json-rpc"
import { modeOf, offeredModes } from "./places"

export interface PageContext {
  readonly styles: Readonly<Record<string, string>>
  readonly timeZone: string
  readonly platform: "web" | "desktop"
}

export const inlineMaxHeight = 600

export function appHostContext(
  place: WidgetPlace,
  context: HostContext,
  page: PageContext,
  tool: JsonObject | undefined,
): JsonObject {
  const { size } = context
  const containerDimensions: JsonObject =
    place === "inline"
      ? size
        ? { width: size.width, maxHeight: inlineMaxHeight }
        : { maxHeight: inlineMaxHeight }
      : size
        ? { width: size.width, height: size.height }
        : {}
  return {
    ...(tool ? { toolInfo: { tool } } : {}),
    theme: context.theme,
    styles: { variables: { ...page.styles } },
    displayMode: modeOf(place),
    availableDisplayModes: [...offeredModes],
    containerDimensions,
    locale: context.locale,
    timeZone: page.timeZone,
    platform: page.platform,
    safeAreaInsets: { ...context.safeArea },
  }
}

export function changedContext(
  before: JsonObject,
  after: JsonObject,
): JsonObject | undefined {
  const changed: Record<string, JsonObject[string]> = {}
  for (const [key, value] of Object.entries(after)) {
    const was = Object.hasOwn(before, key) ? JSON.stringify(before[key]) : undefined
    if (was !== JSON.stringify(value)) changed[key] = value
  }
  return Object.keys(changed).length > 0 ? changed : undefined
}
