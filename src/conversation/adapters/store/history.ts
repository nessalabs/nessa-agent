import {
  createAction,
  createAsyncThunk,
  createSlice,
  nanoid,
  type Dispatch,
} from "@reduxjs/toolkit"

import {
  ControlFailedError,
  ConversationReadFailedError,
  type ConversationEffects,
} from "../../application/ports"
import {
  controlFailureMessage,
  deletedAnyway,
  deletedMessage,
} from "../../application/usecases"
import type { ConversationListing, ConversationSummary } from "../../application/view"
import type { ReadFailure } from "../../model"

export type ConversationHistory = {
  rows: ConversationSummary[] | null
  complete: boolean
  archivedIds: string[]
  failure: ReadFailure | null
  requestId: string | null
  following: boolean
  commandError: string | null
  undoable: { serverConversationId: string; title: string } | null
  latestAction: string | null
  leavingIds: string[]
  deletedIds: string[]
}

const initialState: ConversationHistory = {
  rows: null,
  archivedIds: [],
  failure: null,
  complete: true,
  requestId: null,
  following: false,
  commandError: null,
  undoable: null,
  latestAction: null,
  leavingIds: [],
  deletedIds: [],
}

type Extra = { extra: { conversation: ConversationEffects } }

type HistoryFollow = { stop(): void; refresh(): void }
const historyFollows = new WeakMap<Extra["extra"], HistoryFollow>()

export const followConversations =
  () =>
  (
    dispatch: Dispatch,
    getState: () => { conversationHistory: ConversationHistory },
    extra: Extra["extra"],
  ): (() => void) => {
    historyFollows.get(extra)?.stop()
    let stopped = false
    let generation = ""
    let stops: Array<() => void> = []
    const owner: HistoryFollow = {
      stop() {
        if (stopped) return
        stopped = true
        for (const stop of stops) stop()
        if (historyFollows.get(extra) === owner) historyFollows.delete(extra)
        dispatch(historyFollowStopped({ requestId: generation }))
      },
      refresh() {
        if (stopped) return
        const requestId = (generation = nanoid())
        const previous = stops
        stops = []
        dispatch(historyFollowStarted({ requestId }))
        for (const stop of previous) stop()
        let active: ConversationListing | undefined
        let archived: ConversationListing | undefined
        let knownArchived = new Set(getState().conversationHistory.archivedIds)
        const failures: { active?: ReadFailure; archived?: ReadFailure } = {}
        const current = () => !stopped && generation === requestId
        const publish = () => {
          if (!current() || !active || !archived) return
          const namedArchived = archived.conversations.map((row) => row.sessionId)
          if (archived.complete) knownArchived = new Set(namedArchived)
          else {
            for (const row of active.conversations) knownArchived.delete(row.sessionId)
            for (const id of namedArchived) knownArchived.add(id)
          }
          dispatch(
            historyFollowReceived({
              requestId,
              rows: active.conversations,
              archivedIds: [...knownArchived],
              complete: active.complete && archived.complete,
              failure: failures.active ?? failures.archived ?? null,
            }),
          )
        }
        for (const isArchived of [false, true]) {
          const half = isArchived ? "archived" : "active"
          const stop = extra.conversation.followList(isArchived, {
            list(list) {
              if (!current()) return
              if (isArchived) archived = list
              else active = list
              delete failures[half]
              publish()
            },
            failed(reason, cause) {
              if (!current()) return
              failures[half] = reason
              console.warn(
                "[nessa] conversation list was not refreshed",
                half,
                reason,
                cause,
              )
              dispatch(historyFollowFailed({ requestId, reason }))
            },
          })
          if (current()) stops.push(stop)
          else stop()
        }
      },
    }
    historyFollows.set(extra, owner)
    owner.refresh()
    return () => owner.stop()
  }

function refreshHistory(
  dispatch: (action: ReturnType<typeof listConversations>) => unknown,
  extra: Extra["extra"],
) {
  const held = historyFollows.get(extra)
  if (held) held.refresh()
  else void dispatch(listConversations())
}

export const listConversations = createAsyncThunk<
  { rows: ConversationSummary[]; archivedIds: string[]; complete: boolean },
  void,
  Extra & { rejectValue: ReadFailure }
>("conversationHistory/list", async (_, { extra, rejectWithValue }) => {
  try {
    const [rows, archived] = await Promise.all([
      extra.conversation.list(false),
      extra.conversation.list(true),
    ])
    return {
      rows: rows.conversations,
      archivedIds: archived.conversations.map((row) => row.sessionId),
      complete: rows.complete && archived.complete,
    }
  } catch (error) {
    return rejectWithValue(
      error instanceof ConversationReadFailedError ? error.reason : "unavailable",
    )
  }
})

export const conversationDeleted = createAction<string>("conversationHistory/deleted")

export const conversationArchived = createAction<{
  serverConversationId: string
  archived: boolean
}>("conversationHistory/archived")

export type CommandRejection = {
  message: string
  permanent?: boolean
  deleted?: boolean
}

export const archiveConversation = createAsyncThunk<
  boolean,
  { serverConversationId: string; archived: boolean; title: string },
  Extra & { rejectValue: CommandRejection }
>(
  "conversationHistory/archive",
  async (
    { serverConversationId, archived, title },
    { dispatch, extra, rejectWithValue },
  ) => {
    let applied: boolean
    try {
      applied = await extra.conversation.archive(serverConversationId, archived)
    } catch (error) {
      refreshHistory(dispatch, extra)
      return rejectWithValue(rejection(archived ? "archive" : "unarchive", title, error))
    }
    if (applied) dispatch(conversationArchived({ serverConversationId, archived }))
    refreshHistory(dispatch, extra)
    return applied
  },
)

export const deleteConversation = createAsyncThunk<
  void,
  { serverConversationId: string; title: string },
  Extra & { rejectValue: CommandRejection }
>(
  "conversationHistory/delete",
  async ({ serverConversationId, title }, { dispatch, extra, rejectWithValue }) => {
    try {
      await extra.conversation.delete(serverConversationId)
    } catch (error) {
      refreshHistory(dispatch, extra)
      if (error instanceof ControlFailedError && deletedAnyway(error.reason)) {
        dispatch(conversationDeleted(serverConversationId))
        return rejectWithValue({ message: deletedMessage(error.reason, nameOf(title)) })
      }
      return rejectWithValue(rejection("delete", title, error))
    }
    dispatch(conversationDeleted(serverConversationId))
    refreshHistory(dispatch, extra)
  },
)

function rejection(
  action: "archive" | "unarchive" | "delete",
  title: string,
  error: unknown,
): CommandRejection {
  const name = nameOf(title)
  if (!(error instanceof ControlFailedError && error.outcome === "refused"))
    return {
      message: `The gateway did not confirm whether ${name} was ${action === "delete" ? "deleted" : `${action}d`}. The list shows where it stands.`,
    }
  return {
    message: `Could not ${action} ${name}: ${sentenceOf(error)}`,
    permanent:
      error.reason === "conversation-deleted" ||
      error.reason === "conversation-not-found",
    deleted: error.reason === "conversation-deleted",
  }
}

function nameOf(title: string) {
  return `“${title}”`
}

function sentenceOf(error: ControlFailedError) {
  return controlFailureMessage(error.reason, error.outcome) ?? error.message
}

function asking(
  state: ConversationHistory,
  action: { meta: { requestId: string; arg: { serverConversationId: string } } },
) {
  state.commandError = null
  state.latestAction = action.meta.requestId
  state.leavingIds.push(action.meta.arg.serverConversationId)
}

function settle(state: ConversationHistory, serverConversationId: string) {
  const at = state.leavingIds.indexOf(serverConversationId)
  if (at !== -1) state.leavingIds.splice(at, 1)
}

function known(ids: string[], id: string) {
  if (!ids.includes(id)) ids.push(id)
}

function withdrawUndoOf(state: ConversationHistory, serverConversationId: string) {
  if (state.undoable?.serverConversationId === serverConversationId) state.undoable = null
}

function rejected(
  state: ConversationHistory,
  action: {
    payload?: CommandRejection
    meta: { requestId: string; arg: { serverConversationId: string } }
  },
) {
  const id = action.meta.arg.serverConversationId
  settle(state, id)
  if (action.payload?.deleted) known(state.deletedIds, id)
  if (state.latestAction !== action.meta.requestId) return
  state.commandError = action.payload?.message ?? null
  if (action.payload?.permanent) withdrawUndoOf(state, id)
}

const historySlice = createSlice({
  name: "conversationHistory",
  initialState,
  reducers: {
    historyFollowStarted(state, action: { payload: { requestId: string } }) {
      state.requestId = action.payload.requestId
      state.following = true
    },
    historyFollowStopped(state, action: { payload: { requestId: string } }) {
      if (state.requestId !== action.payload.requestId) return
      state.requestId = null
      state.following = false
    },
    historyFollowReceived(
      state,
      action: {
        payload: {
          requestId: string
          rows: ConversationSummary[]
          archivedIds: string[]
          complete: boolean
          failure: ReadFailure | null
        }
      },
    ) {
      if (!state.following || state.requestId !== action.payload.requestId) return
      state.rows = action.payload.rows
      state.archivedIds = action.payload.archivedIds
      state.complete = action.payload.complete
      state.failure = action.payload.failure
    },
    historyFollowFailed(
      state,
      action: { payload: { requestId: string; reason: ReadFailure } },
    ) {
      if (state.following && state.requestId === action.payload.requestId)
        state.failure = action.payload.reason
    },
    commandErrorCleared(state) {
      state.commandError = null
      state.undoable = null
    },
  },
  extraReducers: (builder) => {
    builder
      .addCase(listConversations.pending, (state, action) => {
        if (state.following) return
        state.requestId = action.meta.requestId
      })
      .addCase(listConversations.fulfilled, (state, action) => {
        if (state.following || state.requestId !== action.meta.requestId) return
        state.rows = action.payload.rows
        state.archivedIds = action.payload.archivedIds
        state.complete = action.payload.complete
        state.failure = null
        state.requestId = null
      })
      .addCase(listConversations.rejected, (state, action) => {
        if (state.following || state.requestId !== action.meta.requestId) return
        state.failure = action.payload ?? "unavailable"
        state.requestId = null
      })
      .addCase(archiveConversation.pending, (state, action) => {
        const { serverConversationId, archived } = action.meta.arg
        if (archived || state.undoable?.serverConversationId !== serverConversationId)
          state.undoable = null
        asking(state, action)
      })
      .addCase(archiveConversation.fulfilled, (state, action) => {
        const { serverConversationId, archived, title } = action.meta.arg
        settle(state, serverConversationId)
        if (state.latestAction !== action.meta.requestId) return
        const applied = action.payload
        state.undoable = applied && archived ? { serverConversationId, title } : null
        if (!applied)
          state.commandError = `The gateway changed nothing for ${nameOf(title)}.`
      })
      .addCase(archiveConversation.rejected, rejected)
      .addCase(deleteConversation.pending, (state, action) => {
        state.undoable = null
        asking(state, action)
      })
      .addCase(deleteConversation.fulfilled, (state, action) => {
        settle(state, action.meta.arg.serverConversationId)
      })
      .addCase(deleteConversation.rejected, rejected)
      .addCase(conversationArchived, (state, action) => {
        const { serverConversationId, archived } = action.payload
        state.archivedIds = archived
          ? [...new Set([...state.archivedIds, serverConversationId])]
          : state.archivedIds.filter((id) => id !== serverConversationId)
        if (archived)
          state.rows =
            state.rows?.filter((row) => row.sessionId !== serverConversationId) ?? null
      })
      .addCase(conversationDeleted, (state, action) => {
        known(state.deletedIds, action.payload)
        withdrawUndoOf(state, action.payload)
        state.rows = state.rows?.filter((row) => row.sessionId !== action.payload) ?? null
      })
  },
})

export const conversationHistoryReducer = historySlice.reducer
export const {
  commandErrorCleared,
  historyFollowStarted,
  historyFollowStopped,
  historyFollowReceived,
  historyFollowFailed,
} = historySlice.actions
