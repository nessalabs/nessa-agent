import type { AppViewRef } from "./pane-item"

export interface AppViewEntry extends AppViewRef {
  readonly title: string
  readonly appName: string
  readonly opens: "here" | "beside"
}

export type AppViewPlace = "sidebar" | "pane"
