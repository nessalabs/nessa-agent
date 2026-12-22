import type { AppViewRef } from "./pane-item"

export type Opens = "here" | "beside"

export interface AppViewEntry extends AppViewRef {
  readonly title: string
  readonly appName: string
  readonly opens: Opens
}

export type AppViewPlace = "sidebar" | "pane"
