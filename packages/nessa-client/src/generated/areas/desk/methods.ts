/* eslint-disable */
/* Generated from protocol/product/manifest.json. Do not edit. */
import type {
  AgentTabsFollowed,
  BookmarksChangeParams,
  BookmarksChangeResult,
  BookmarksFollowParams,
  BookmarksFollowed,
  BookmarksListParams,
  BookmarksListResult,
  BrowserPagesListParams,
  BrowserPagesListResult,
  FollowsStopParams,
  GatewayDrainResult,
  GatewayGetActivityResult,
  GatewayGetReachResult,
  GatewaySetAutoContinueParams,
  GatewaySetAutoContinueResult,
  LocalPagesReadParams,
  LocalPagesReadResult,
  LocalPagesRequestParams,
  LocalPagesRequestResult,
  PreviewOpenResult,
  PreviewsOpenParams,
  RemindersDeleteParams,
  RemindersDeleteResult,
  RemindersFollowParams,
  RemindersFollowed,
  RemindersListParams,
  RemindersListResult,
  RemindersSetParams,
  RemindersSetResult,
  ServerHealthResult,
  TerminalResumeState,
  TerminalViewParams,
  TerminalsCloseParams,
  TerminalsDeleteSavedParams,
  TerminalsDetachParams,
  TerminalsGetHistoryParams,
  TerminalsGetTextParams,
  TerminalsGetTextResult,
  TerminalsListResult,
  TerminalsOpenParams,
  TerminalsOpenResult,
  TerminalsRenameParams,
  TerminalsSetResumeSettingsParams,
  TerminalsWriteParams,
  WindowAnswerParams,
  WindowAnswerResult,
  WindowAnswerScreenParams,
  WindowAnswerScreenResult,
  WindowArrangeParams,
  WindowClosePaneParams,
  WindowFollowAgentTabsParams,
  WindowOpenTabParams,
  WindowOpenTabResult,
  WindowPublishBrowserPagesParams,
  WindowPublishParams,
  WindowPublishResult,
  WindowShowParams,
  WindowShowResult,
  WorkspaceControlResult,
  WorkspaceReadResult,
} from "./types.js"
import type {
  ConnectionAuthenticateParams,
  ConnectionReady,
  ConnectionRefreshParams,
  EmptyResult,
} from "../shared/types.js"

export interface AreaMethods {
  "connection.authenticate": {
    params: ConnectionAuthenticateParams
    result: ConnectionReady
  }
  "connection.get": { params: Record<string, never>; result: ConnectionReady }
  "connection.refresh": { params: ConnectionRefreshParams; result: ConnectionReady }
  "gateway.getHealth": {
    params: Record<string, never>
    result: ServerHealthResult
    errors: never
  }
  "gateway.getReach": {
    params: Record<string, never>
    result: GatewayGetReachResult
    errors: never
  }
  "gateway.getActivity": {
    params: Record<string, never>
    result: GatewayGetActivityResult
    errors: never
  }
  "gateway.drain": {
    params: Record<string, never>
    result: GatewayDrainResult
    errors: never
  }
  "gateway.reopen": { params: Record<string, never>; result: EmptyResult; errors: never }
  "window.openTab": { params: WindowOpenTabParams; result: WindowOpenTabResult }
  "window.show": {
    params: WindowShowParams
    result: WindowShowResult
    errors: "not_found"
  }
  "follows.stop": { params: FollowsStopParams; result: EmptyResult; errors: never }
  "gateway.setAutoContinue": {
    params: Omit<GatewaySetAutoContinueParams, "requestId">
    result: GatewaySetAutoContinueResult
    requestId: true
    errors: never
  }
  "window.publish": {
    params: WindowPublishParams
    result: WindowPublishResult
    errors: never
  }
  "window.answer": {
    params: WindowAnswerParams
    result: WindowAnswerResult
    errors: never
  }
  "window.answerScreen": {
    params: Omit<WindowAnswerScreenParams, "requestId">
    result: WindowAnswerScreenResult
    requestId: true
    errors: never
  }
  "window.get": {
    params: Record<string, never>
    result: WorkspaceReadResult
    errors: never
  }
  "window.arrange": {
    params: WindowArrangeParams
    result: WorkspaceControlResult
    errors:
      | "session_not_found"
      | "window_unavailable"
      | "window_busy"
      | "window_not_answering"
      | "audit_unavailable"
      | "session_not_listed"
      | "not_on_screen"
      | "tab_not_found"
      | "no_session_list"
      | "no_session_focused"
      | "no_room"
      | "covered"
  }
  "window.closePane": {
    params: WindowClosePaneParams
    result: WorkspaceControlResult
    errors:
      | "session_not_found"
      | "window_unavailable"
      | "window_busy"
      | "window_not_answering"
      | "audit_unavailable"
      | "session_not_listed"
      | "not_on_screen"
      | "tab_not_found"
      | "no_session_list"
      | "no_session_focused"
      | "no_room"
      | "covered"
  }
  "previews.open": {
    params: PreviewsOpenParams
    result: PreviewOpenResult
    errors: "preview_unavailable" | "preview_service_unavailable" | "preview_limit"
  }
  "terminals.open": {
    params: Omit<TerminalsOpenParams, "requestId">
    result: TerminalsOpenResult
    requestId: true
    errors:
      | "project_not_found"
      | "session_not_found"
      | "terminal_folder_missing"
      | "terminal_limit_reached"
      | "terminal_start_failed"
      | "terminal_not_found"
  }
  "terminals.list": {
    params: Record<string, never>
    result: TerminalsListResult
    errors: never
  }
  "terminals.attach": {
    params: TerminalViewParams
    result: EmptyResult
    errors: "terminal_not_found" | "terminal_limit_reached"
  }
  "terminals.focus": {
    params: TerminalViewParams
    result: EmptyResult
    errors: "terminal_not_found"
  }
  "terminals.fit": {
    params: TerminalViewParams
    result: EmptyResult
    errors: "terminal_not_found"
  }
  "terminals.detach": {
    params: TerminalsDetachParams
    result: EmptyResult
    errors: "terminal_not_found"
  }
  "terminals.write": {
    params: TerminalsWriteParams
    result: EmptyResult
    errors: "terminal_not_found"
  }
  "terminals.getHistory": {
    params: TerminalsGetHistoryParams
    result: EmptyResult
    errors: "terminal_not_found"
  }
  "terminals.getText": {
    params: TerminalsGetTextParams
    result: TerminalsGetTextResult
    errors: "terminal_not_found" | "terminal_limit_reached"
  }
  "terminals.close": {
    params: TerminalsCloseParams
    result: EmptyResult
    errors: "terminal_not_found" | "terminal_resume_unavailable"
  }
  "terminals.rename": {
    params: TerminalsRenameParams
    result: EmptyResult
    errors: "terminal_not_found" | "terminal_closing" | "terminal_resume_unavailable"
  }
  "terminals.getResumeSettings": {
    params: Record<string, never>
    result: TerminalResumeState
    errors: never
  }
  "terminals.setResumeSettings": {
    params: TerminalsSetResumeSettingsParams
    result: TerminalResumeState
    errors:
      | "terminal_resume_unavailable"
      | "terminal_resume_rule_limit_reached"
      | "terminal_resume_rule_invalid"
  }
  "terminals.deleteSaved": {
    params: TerminalsDeleteSavedParams
    result: TerminalResumeState
    errors: "terminal_not_found" | "terminal_resume_unavailable"
  }
  "localPages.request": {
    params: Omit<LocalPagesRequestParams, "requestId">
    result: LocalPagesRequestResult
    requestId: true
    errors:
      | "project_not_found"
      | "local_page_unreachable"
      | "local_page_timeout"
      | "local_page_port_refused"
  }
  "localPages.read": {
    params: LocalPagesReadParams
    result: LocalPagesReadResult
    errors: "local_page_answer_gone"
  }
  "window.publishBrowserPages": {
    params: Omit<WindowPublishBrowserPagesParams, "requestId">
    result: EmptyResult
    requestId: true
    errors: never
  }
  "browserPages.list": {
    params: BrowserPagesListParams
    result: BrowserPagesListResult
    errors: "project_not_found"
  }
  "bookmarks.list": {
    params: BookmarksListParams
    result: BookmarksListResult
    errors: never
  }
  "bookmarks.follow": {
    params: BookmarksFollowParams
    result: EmptyResult
    change: BookmarksFollowed
    errors: "follow_limit_reached"
  }
  "bookmarks.change": {
    params: Omit<BookmarksChangeParams, "requestId">
    result: BookmarksChangeResult
    requestId: true
    errors:
      | "bookmark_not_found"
      | "bookmark_folder_not_found"
      | "bookmark_place_gone"
      | "bookmark_inside_itself"
      | "bookmark_too_deep"
      | "bookmark_id_taken"
      | "bookmarks_full"
      | "bookmark_folders_full"
  }
  "reminders.list": {
    params: RemindersListParams
    result: RemindersListResult
    errors: never
  }
  "reminders.follow": {
    params: RemindersFollowParams
    result: EmptyResult
    change: RemindersFollowed
    errors: "follow_limit_reached"
  }
  "reminders.set": {
    params: Omit<RemindersSetParams, "requestId">
    result: RemindersSetResult
    requestId: true
    errors: "reminder_session_not_found" | "reminders_full"
  }
  "reminders.delete": {
    params: Omit<RemindersDeleteParams, "requestId">
    result: RemindersDeleteResult
    requestId: true
    errors: never
  }
  "window.followAgentTabs": {
    params: WindowFollowAgentTabsParams
    result: EmptyResult
    change: AgentTabsFollowed
    errors: "follow_limit_reached"
  }
}

export const areaMethodNames = {
  ConnectionAuthenticate: "connection.authenticate",
  ConnectionGet: "connection.get",
  ConnectionRefresh: "connection.refresh",
  GatewayGetHealth: "gateway.getHealth",
  GatewayGetReach: "gateway.getReach",
  GatewayGetActivity: "gateway.getActivity",
  GatewayDrain: "gateway.drain",
  GatewayReopen: "gateway.reopen",
  WindowOpenTab: "window.openTab",
  WindowShow: "window.show",
  FollowsStop: "follows.stop",
  GatewaySetAutoContinue: "gateway.setAutoContinue",
  WindowPublish: "window.publish",
  WindowAnswer: "window.answer",
  WindowAnswerScreen: "window.answerScreen",
  WindowGet: "window.get",
  WindowArrange: "window.arrange",
  WindowClosePane: "window.closePane",
  PreviewsOpen: "previews.open",
  TerminalsOpen: "terminals.open",
  TerminalsList: "terminals.list",
  TerminalsAttach: "terminals.attach",
  TerminalsFocus: "terminals.focus",
  TerminalsFit: "terminals.fit",
  TerminalsDetach: "terminals.detach",
  TerminalsWrite: "terminals.write",
  TerminalsGetHistory: "terminals.getHistory",
  TerminalsGetText: "terminals.getText",
  TerminalsClose: "terminals.close",
  TerminalsRename: "terminals.rename",
  TerminalsGetResumeSettings: "terminals.getResumeSettings",
  TerminalsSetResumeSettings: "terminals.setResumeSettings",
  TerminalsDeleteSaved: "terminals.deleteSaved",
  LocalPagesRequest: "localPages.request",
  LocalPagesRead: "localPages.read",
  WindowPublishBrowserPages: "window.publishBrowserPages",
  BrowserPagesList: "browserPages.list",
  BookmarksList: "bookmarks.list",
  BookmarksFollow: "bookmarks.follow",
  BookmarksChange: "bookmarks.change",
  RemindersList: "reminders.list",
  RemindersFollow: "reminders.follow",
  RemindersSet: "reminders.set",
  RemindersDelete: "reminders.delete",
  WindowFollowAgentTabs: "window.followAgentTabs",
} as const
export const areaReadyMethods = [
  "connection.get",
  "connection.refresh",
  "gateway.getHealth",
  "gateway.getReach",
  "gateway.getActivity",
  "gateway.drain",
  "gateway.reopen",
  "window.openTab",
  "window.show",
  "follows.stop",
  "gateway.setAutoContinue",
  "window.publish",
  "window.answer",
  "window.answerScreen",
  "window.get",
  "window.arrange",
  "window.closePane",
  "previews.open",
  "terminals.open",
  "terminals.list",
  "terminals.attach",
  "terminals.focus",
  "terminals.fit",
  "terminals.detach",
  "terminals.write",
  "terminals.getHistory",
  "terminals.getText",
  "terminals.close",
  "terminals.rename",
  "terminals.getResumeSettings",
  "terminals.setResumeSettings",
  "terminals.deleteSaved",
  "localPages.request",
  "localPages.read",
  "window.publishBrowserPages",
  "browserPages.list",
  "bookmarks.list",
  "bookmarks.follow",
  "bookmarks.change",
  "reminders.list",
  "reminders.follow",
  "reminders.set",
  "reminders.delete",
  "window.followAgentTabs",
] as const
export const areaMethodGrants = {
  "connection.authenticate": null,
  "connection.get": null,
  "connection.refresh": null,
  "gateway.getHealth": "machines.read",
  "gateway.getReach": "machines.read",
  "gateway.getActivity": "machines.manage",
  "gateway.drain": "machines.manage",
  "gateway.reopen": "machines.manage",
  "window.openTab": "window.change",
  "window.show": "window.change",
  "follows.stop": null,
  "gateway.setAutoContinue": "machines.manage",
  "window.publish": "window.change",
  "window.answer": "window.change",
  "window.answerScreen": "window.change",
  "window.get": "window.read",
  "window.arrange": "window.change",
  "window.closePane": "window.change",
  "previews.open": "window.manage",
  "terminals.open": "terminals.manage",
  "terminals.list": "terminals.manage",
  "terminals.attach": "terminals.manage",
  "terminals.focus": "terminals.manage",
  "terminals.fit": "terminals.manage",
  "terminals.detach": "terminals.manage",
  "terminals.write": "terminals.manage",
  "terminals.getHistory": "terminals.manage",
  "terminals.getText": "terminals.manage",
  "terminals.close": "terminals.manage",
  "terminals.rename": "terminals.manage",
  "terminals.getResumeSettings": "terminals.manage",
  "terminals.setResumeSettings": "terminals.manage",
  "terminals.deleteSaved": "terminals.manage",
  "localPages.request": "terminals.manage",
  "localPages.read": "terminals.manage",
  "window.publishBrowserPages": "window.change",
  "browserPages.list": "projects.read",
  "bookmarks.list": "window.read",
  "bookmarks.follow": "window.read",
  "bookmarks.change": "window.change",
  "reminders.list": "window.read",
  "reminders.follow": "window.read",
  "reminders.set": "window.change",
  "reminders.delete": "window.change",
  "window.followAgentTabs": "window.read",
} as const
export const areaEventNames = {
  FollowsChanged: "follows.changed",
  FollowsEnded: "follows.ended",
  WindowAsked: "window.asked",
  WindowScreenAsked: "window.screenAsked",
  WindowScreenEnded: "window.screenEnded",
  TerminalsOutputAdded: "terminals.outputAdded",
  TerminalsListChanged: "terminals.listChanged",
} as const
