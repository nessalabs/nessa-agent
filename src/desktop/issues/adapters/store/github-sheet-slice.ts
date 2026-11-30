import { createSlice, type PayloadAction } from "@reduxjs/toolkit"
import {
  closedSheet,
  stepGithubSheet,
  type GithubSheet,
  type GithubSheetEvent,
} from "../../model/github-sheet"

const githubSheetSlice = createSlice({
  name: "issues/githubSheet",
  initialState: closedSheet as GithubSheet,
  reducers: {
    githubSheetStepped: (state, { payload }: PayloadAction<GithubSheetEvent>) =>
      stepGithubSheet(state, payload),
  },
})

export const githubSheetActions = githubSheetSlice.actions
export const githubSheetReducer = githubSheetSlice.reducer

export const selectGithubSheet = (state: { issues: { github: GithubSheet } }) =>
  state.issues.github
