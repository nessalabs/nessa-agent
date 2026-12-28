import type { Release } from "../../host"

export const UPDATE_TAB_ID = "nessa:update"

export interface UpdateState {
  release: Release | null
  offer: Release | null
  dismissed: readonly string[]
  stage: "quiet" | "noticed" | "downloading" | "installing" | "failed"
  downloaded: number
  total: number | null
}

export const noUpdate: UpdateState = {
  release: null,
  offer: null,
  dismissed: [],
  stage: "quiet",
  downloaded: 0,
  total: null,
}

export type UpdateEvent =
  | { kind: "announced"; release: Release }
  | { kind: "install" }
  | { kind: "dismiss" }
  | { kind: "progress"; downloaded: number; total: number | null }
  | { kind: "failed" }
  | { kind: "withdrawn" }
  | { kind: "closed" }

function dismissed(state: UpdateState, version: string): boolean {
  return state.dismissed.includes(version)
}

export function afterUpdate(before: UpdateState, event: UpdateEvent): UpdateState {
  const state = offered(before, event)
  switch (event.kind) {
    case "announced": {
      const replacesFailed =
        state.stage === "failed" && state.release?.version !== event.release.version
      if (state.stage !== "quiet" && state.stage !== "noticed" && !replacesFailed)
        return state
      if (dismissed(state, event.release.version)) return state
      return {
        ...state,
        release: event.release,
        stage: "noticed",
        downloaded: 0,
        total: null,
      }
    }
    case "install": {
      if (state.release === null) return state
      if (state.stage !== "noticed" && state.stage !== "failed") return state
      return { ...state, stage: "downloading", downloaded: 0, total: null }
    }
    case "dismiss": {
      if (state.stage !== "noticed" || state.release === null) return state
      return turnedDown(state, state.release.version)
    }
    case "progress": {
      if (state.stage !== "downloading" && state.stage !== "installing") return state
      return { ...state, downloaded: event.downloaded, total: event.total }
    }
    case "failed": {
      if (state.release === null) return state
      const failed: UpdateState = { ...state, stage: "failed" }
      return state.offer === null
        ? failed
        : afterUpdate(failed, { kind: "announced", release: state.offer })
    }
    case "withdrawn": {
      if (state.stage !== "noticed") return state
      return { ...state, release: null, stage: "quiet" }
    }
    case "closed": {
      if (state.release === null) return state
      if (state.stage === "downloading") return { ...state, stage: "installing" }
      if (state.stage !== "failed") return state
      return turnedDown(state, state.release.version)
    }
  }
}

function offered(state: UpdateState, event: UpdateEvent): UpdateState {
  if (event.kind === "announced") return { ...state, offer: event.release }
  if (event.kind === "withdrawn") return { ...state, offer: null }
  return state
}

function turnedDown(state: UpdateState, version: string): UpdateState {
  return {
    ...state,
    release: null,
    dismissed: [...state.dismissed, version],
    stage: "quiet",
  }
}

export interface UpdateNotice {
  version: string
  installLabel: string
  dismissLabel: string
}

export function updateNotice(state: UpdateState): UpdateNotice | null {
  if (state.stage !== "noticed" || state.release === null) return null
  const version = state.release.version
  return {
    version,
    installLabel: `Install update ${version}`,
    dismissLabel: `Dismiss update ${version}`,
  }
}

export interface ReleaseNotes {
  title: string | null
  points: readonly string[]
  empty: string | null
}

export function releaseNotes(notes: string | null): ReleaseNotes {
  const lines = (notes ?? "")
    .split("\n")
    .map((line) => line.replace(/^\s*[-*•]\s+/, "").trim())
    .filter((line) => line.length > 0)
  const [title, ...points] = lines
  if (title === undefined) {
    return {
      title: null,
      points: [],
      empty: "This release published no notes.",
    }
  }
  return { title, points, empty: null }
}

export type UpdateProgress =
  | {
      kind: "downloading"
      label: string
      percent: number | null
    }
  | {
      kind: "failed"
      statement: string
      retryLabel: string
    }

export interface UpdateTab {
  from: string
  to: string
  headline: string
  notes: ReleaseNotes
  progress: UpdateProgress
  closeable: boolean
}

export function updateTab(state: UpdateState): UpdateTab | null {
  if (state.release === null) return null
  if (state.stage !== "downloading" && state.stage !== "failed") return null
  const progress: UpdateProgress =
    state.stage === "failed"
      ? {
          kind: "failed",
          statement: "The download did not finish. Nessa is still on the version it had.",
          retryLabel: `Retry update ${state.release.version}`,
        }
      : {
          kind: "downloading",
          label: "Downloading",
          percent: downloadedPercent(state),
        }
  return {
    from: state.release.from,
    to: state.release.version,
    headline: updateHeadline(progress),
    notes: releaseNotes(state.release.notes),
    progress,
    closeable: true,
  }
}

function updateHeadline(progress: UpdateProgress): string {
  if (progress.kind === "failed") return "The update did not install"
  if (progress.percent === 100) return "Restarting to finish the update"
  return "Downloading the update"
}

function downloadedPercent(state: UpdateState): number | null {
  if (state.total === null || state.total <= 0) return null
  return Math.min(100, Math.floor((state.downloaded / state.total) * 100))
}
