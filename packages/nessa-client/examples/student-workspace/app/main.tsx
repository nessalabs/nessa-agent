import * as React from "react"
import { createRoot } from "react-dom/client"
import type { NessaPage } from "@nessa/client"

import "@nessa-ui/react/app.css"
import "./styles.css"

import { App } from "./App"

type Theme = NessaPage["theme"]

function applyTheme(theme: Theme) {
  const root = document.documentElement
  root.dataset.theme = theme
  root.classList.toggle("dark", theme === "dark")
  root.style.colorScheme = theme
}

function standaloneTheme(): Theme {
  const param = new URLSearchParams(window.location.search).get("theme")
  if (param === "dark" || param === "light") return param
  return window.matchMedia("(prefers-color-scheme: dark)").matches ? "dark" : "light"
}

const { nessa } = window as Window & { readonly nessa?: NessaPage }

applyTheme(nessa ? nessa.theme : standaloneTheme())
nessa?.onTheme(applyTheme)

const container = document.getElementById("root")

if (container)
  createRoot(container).render(<App clock={() => Date.now()} nessa={nessa} />)
