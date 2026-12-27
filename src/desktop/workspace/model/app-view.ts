import type { ViewOpens } from "../../model/view-opens"
import type { AppViewRef } from "./pane-item"

export interface AppViewEntry extends AppViewRef {
  readonly title: string
  readonly appName: string
  readonly opens: ViewOpens
}

export type AppViewPlace = "sidebar" | "pane" | "newTab" | "focus"

export type ShownPlace = AppViewPlace | "tab"
