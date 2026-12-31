/* eslint-disable */
/* Generated from protocol/product/v1.json and manifest.json. Do not edit. */
export type AreaShapeName =
  | "AgentTabsFollowed"
  | "BookmarkHeld"
  | "BookmarkItem"
  | "BookmarksChangeResult"
  | "BookmarksFollowed"
  | "BookmarksListResult"
  | "BrowserPage"
  | "BrowserPagesListResult"
  | "DrawingStep"
  | "DrawnColor"
  | "DrawnGuess"
  | "DrawnHeight"
  | "DrawnKind"
  | "DrawnMove"
  | "DrawnPart"
  | "DrawnSpot"
  | "FollowRefusal"
  | "FollowsChanged"
  | "FollowsEnded"
  | "GatewayDrainResult"
  | "GatewayGetActivityResult"
  | "GatewayGetReachResult"
  | "GatewayRuntimeStatus"
  | "GatewaySetAutoContinueResult"
  | "GuessWay"
  | "LineLetters"
  | "LocalPageHeader"
  | "LocalPagesReadResult"
  | "LocalPagesRequestResult"
  | "PreviewOpenResult"
  | "Reminder"
  | "RemindersDeleteResult"
  | "RemindersFollowed"
  | "RemindersListResult"
  | "RemindersSetResult"
  | "ScreenAction"
  | "ScreenActionKind"
  | "ScreenAsk"
  | "ScreenClickKind"
  | "ScreenDrawing"
  | "ScreenEnded"
  | "ScreenMark"
  | "ScreenMarkKind"
  | "ScreenReply"
  | "ScreenSpot"
  | "ScreenTrips"
  | "ServerHealthResult"
  | "TabKind"
  | "TerminalId"
  | "TerminalListed"
  | "TerminalOutput"
  | "TerminalProgramStatus"
  | "TerminalResumeRule"
  | "TerminalResumeState"
  | "TerminalSavedProgram"
  | "TerminalSummary"
  | "TerminalViewId"
  | "TerminalsGetTextResult"
  | "TerminalsListResult"
  | "TerminalsOpenResult"
  | "TerminalsSetResumeSettingsParams"
  | "TripRow"
  | "WebhookNativeMutations"
  | "WebhookPendingOutcome"
  | "WebhookRefusal"
  | "WebhookStatus"
  | "WindowAnswerResult"
  | "WindowAnswerScreenResult"
  | "WindowAsk"
  | "WindowOpenTabResult"
  | "WindowPublishResult"
  | "WindowShowResult"
  | "WorkspaceAction"
  | "WorkspaceActionKind"
  | "WorkspaceArrangement"
  | "WorkspaceColumn"
  | "WorkspaceControlResult"
  | "WorkspaceOpenPlace"
  | "WorkspaceOpenWindow"
  | "WorkspacePane"
  | "WorkspacePaneItem"
  | "WorkspacePaneKind"
  | "WorkspacePanel"
  | "WorkspacePluginView"
  | "WorkspaceReadResult"
  | "WorkspaceShowing"
  | "WorkspaceView"
  | "WorkspaceWidget"
  | "WorkspaceWindow"
export const areaShapeSources: Readonly<Record<AreaShapeName, string>> = {
  AgentTabsFollowed:
    '{"type":["object"],"additionalProperties":false,"properties":{"tabs":{"type":["array"],"items":{"type":["string"],"maxLength":24}}},"required":["tabs"]}',
  BookmarkHeld:
    '{"type":["object"],"additionalProperties":false,"properties":{"itemId":{"type":["string"],"minLength":1,"maxLength":64,"pattern":"^[A-Za-z0-9_-]+$"},"keptId":{"type":["string"],"minLength":1,"maxLength":64,"pattern":"^[A-Za-z0-9_-]+$"}},"required":["itemId","keptId"]}',
  BookmarkItem:
    '{"type":["object"],"additionalProperties":false,"properties":{"itemId":{"type":["string"],"minLength":1,"maxLength":64,"pattern":"^[A-Za-z0-9_-]+$"},"name":{"type":["string"],"minLength":1,"maxLength":200},"url":{"type":["string"],"minLength":1,"maxLength":2048},"folderId":{"type":["string"],"minLength":1,"maxLength":64,"pattern":"^[A-Za-z0-9_-]+$"}},"required":["itemId","name"]}',
  BookmarksChangeResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"revision":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"held":{"type":["array"],"maxItems":100,"items":{"$ref":"BookmarkHeld"}}},"required":["revision","held"]}',
  BookmarksFollowed:
    '{"type":["object"],"additionalProperties":false,"properties":{"revision":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"items":{"type":["array"],"maxItems":1200,"items":{"$ref":"BookmarkItem"}}},"required":["revision","items"]}',
  BookmarksListResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"revision":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"items":{"type":["array"],"maxItems":1200,"items":{"$ref":"BookmarkItem"}},"next":{"type":["string"],"minLength":1,"maxLength":64}},"required":["revision","items"]}',
  BrowserPage:
    '{"type":["object"],"additionalProperties":false,"properties":{"pageId":{"type":["string"],"minLength":1,"maxLength":256},"title":{"type":["string"],"minLength":0,"maxLength":256},"address":{"type":["string"],"minLength":1,"maxLength":2048},"open":{"type":["boolean"]},"visitedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["pageId","title","address","open","visitedAtMs"]}',
  BrowserPagesListResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"items":{"type":["array"],"maxItems":200,"items":{"$ref":"BrowserPage"}},"complete":{"type":["boolean"]}},"required":["items","complete"]}',
  DrawingStep:
    '{"type":["object"],"additionalProperties":false,"properties":{"text":{"type":["string"],"minLength":1,"maxLength":140},"hidden":{"type":["array"],"minItems":1,"maxItems":40,"items":{"type":["string"],"minLength":1,"maxLength":24}},"moved":{"type":["array"],"minItems":1,"maxItems":40,"items":{"$ref":"DrawnMove"}},"heights":{"type":["array"],"minItems":1,"maxItems":40,"items":{"$ref":"DrawnHeight"}}},"required":[]}',
  DrawnColor:
    '{"type":["string"],"enum":["ink","gray","white","blue","green","yellow","red","brown"]}',
  DrawnGuess:
    '{"type":["object"],"additionalProperties":false,"properties":{"way":{"$ref":"GuessWay"},"answer":{"type":["integer"],"minimum":0,"maximum":1600},"within":{"type":["integer"],"minimum":1,"maximum":200},"right":{"type":["string"],"minLength":1,"maxLength":140},"low":{"type":["string"],"minLength":1,"maxLength":140},"high":{"type":["string"],"minLength":1,"maxLength":140}},"required":["way","answer","within","right","low","high"]}',
  DrawnHeight:
    '{"type":["object"],"additionalProperties":false,"properties":{"name":{"type":["string"],"minLength":1,"maxLength":24},"height":{"type":["integer"],"minimum":0,"maximum":900}},"required":["name","height"]}',
  DrawnKind: '{"type":["string"],"enum":["line","arrow","box","circle","shape","word"]}',
  DrawnMove:
    '{"type":["object"],"additionalProperties":false,"properties":{"names":{"type":["array"],"minItems":1,"maxItems":40,"items":{"type":["string"],"minLength":1,"maxLength":24}},"x":{"type":["integer"],"minimum":-1600,"maximum":1600},"y":{"type":["integer"],"minimum":-900,"maximum":900}},"required":["names","x","y"]}',
  DrawnPart:
    '{"type":["object"],"additionalProperties":false,"properties":{"name":{"type":["string"],"minLength":1,"maxLength":24},"kind":{"$ref":"DrawnKind"},"color":{"$ref":"DrawnColor"},"points":{"type":["array"],"minItems":1,"maxItems":24,"items":{"$ref":"DrawnSpot"}},"word":{"type":["string"],"minLength":1,"maxLength":24},"filled":{"type":["boolean"]}},"required":["name","kind","color","points"]}',
  DrawnSpot:
    '{"type":["object"],"additionalProperties":false,"properties":{"x":{"type":["integer"],"minimum":0,"maximum":1600},"y":{"type":["integer"],"minimum":0,"maximum":900}},"required":["x","y"]}',
  FollowRefusal:
    '{"type":["object"],"additionalProperties":false,"properties":{"code":{"type":["string"],"minLength":1,"maxLength":64},"details":{}},"required":["code"]}',
  FollowsChanged:
    '{"type":["object"],"additionalProperties":false,"properties":{"followId":{"$ref":"FollowId"},"place":{"$ref":"FollowPlace"},"whole":{"type":["boolean"],"const":true},"more":{"type":["boolean"],"const":true},"change":{}},"required":["followId"]}',
  FollowsEnded:
    '{"type":["object"],"additionalProperties":false,"properties":{"followId":{"$ref":"FollowId"},"again":{"type":["boolean"]},"refusal":{"$ref":"FollowRefusal"}},"required":["followId","again"]}',
  GatewayDrainResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"drained":{"type":["boolean"]},"activity":{"$ref":"GatewayGetActivityResult"}},"required":["drained","activity"]}',
  GatewayGetActivityResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"busy":{"type":["boolean"]},"runningSessions":{"type":["integer"],"minimum":0},"backgroundCommands":{"type":["integer"],"minimum":0},"appCalls":{"type":["integer"],"minimum":0},"openTerminals":{"type":["integer"],"minimum":0}},"required":["busy","runningSessions","backgroundCommands","appCalls","openTerminals"]}',
  GatewayGetReachResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"tunnel":{"type":["string","null"],"maxLength":270},"relay":{"type":["string"],"minLength":3,"maxLength":255,"x-utf8MaxBytes":255}},"required":["tunnel"]}',
  GatewayRuntimeStatus:
    '{"type":["string"],"enum":["ready","starting","unavailable","error"]}',
  GatewaySetAutoContinueResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"enabled":{"type":["boolean"]}},"required":["requestId","enabled"]}',
  GuessWay: '{"type":["string"],"enum":["height","across"]}',
  LineLetters: '{"type":["string"],"enum":["white","black"]}',
  LocalPageHeader:
    '{"type":["object"],"additionalProperties":false,"properties":{"name":{"type":["string"],"minLength":1,"maxLength":256},"value":{"type":["string"],"maxLength":16384}},"required":["name","value"]}',
  LocalPagesReadResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"body":{"type":["string"],"minLength":4,"maxLength":61440}},"required":["body"]}',
  LocalPagesRequestResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"status":{"type":["integer"],"minimum":200,"maximum":999},"headers":{"type":["array"],"maxItems":128,"items":{"$ref":"LocalPageHeader"}},"size":{"type":["integer"],"minimum":0,"maximum":4194304},"truncated":{"type":["boolean"]},"body":{"type":["string"],"maxLength":61440},"answerId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"leftOut":{"type":["array"],"maxItems":64,"items":{"type":["string"],"maxLength":256}}},"required":["status","headers","size","truncated","body","leftOut"]}',
  PreviewOpenResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"ticket":{"type":["string"],"minLength":1,"maxLength":64}},"required":["ticket"]}',
  Reminder:
    '{"type":["object"],"additionalProperties":false,"properties":{"sessionId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"untilMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["sessionId"]}',
  RemindersDeleteResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"revision":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["revision"]}',
  RemindersFollowed:
    '{"type":["object"],"additionalProperties":false,"properties":{"revision":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"items":{"type":["array"],"maxItems":500,"items":{"$ref":"Reminder"}}},"required":["revision","items"]}',
  RemindersListResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"revision":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"items":{"type":["array"],"maxItems":500,"items":{"$ref":"Reminder"}}},"required":["revision","items"]}',
  RemindersSetResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"revision":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["revision"]}',
  ScreenAction:
    '{"type":["object"],"additionalProperties":false,"properties":{"kind":{"$ref":"ScreenActionKind"},"text":{"type":["string"],"minLength":1,"maxLength":20000},"reading":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"replace":{"type":["string"],"minLength":1,"maxLength":20000},"at":{"$ref":"ScreenSpot"},"copy":{"type":["string"],"minLength":1,"maxLength":20000},"marks":{"type":["array"],"minItems":1,"maxItems":5,"items":{"$ref":"ScreenMark"}},"drawing":{"$ref":"ScreenDrawing"},"trips":{"$ref":"ScreenTrips"},"reply":{"$ref":"ScreenReply"},"name":{"type":["string"],"minLength":1,"maxLength":80},"reason":{"type":["string"],"minLength":1,"maxLength":140},"clickKind":{"$ref":"ScreenClickKind"}},"required":["kind"]}',
  ScreenActionKind: '{"type":["string"],"enum":["read","type","show","click","look"]}',
  ScreenAsk:
    '{"type":["object"],"additionalProperties":false,"properties":{"commandId":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"turnId":{"type":["string"],"minLength":1,"maxLength":200},"action":{"$ref":"ScreenAction"}},"required":["commandId","turnId","action"]}',
  ScreenClickKind: '{"type":["string"],"enum":["asked","unsure","changes"]}',
  ScreenDrawing:
    '{"type":["object"],"additionalProperties":false,"properties":{"parts":{"type":["array"],"minItems":1,"maxItems":40,"items":{"$ref":"DrawnPart"}},"steps":{"type":["array"],"minItems":1,"maxItems":8,"items":{"$ref":"DrawingStep"}},"guess":{"$ref":"DrawnGuess"}},"required":["parts","steps"]}',
  ScreenEnded:
    '{"type":["object"],"additionalProperties":false,"properties":{"turnId":{"type":["string"],"minLength":1,"maxLength":200},"askId":{"type":["string"],"minLength":32,"maxLength":32,"pattern":"^[0-9a-f]{32}$"},"isTaken":{"type":["boolean"]}},"required":["turnId"]}',
  ScreenMark:
    '{"type":["object"],"additionalProperties":false,"properties":{"kind":{"$ref":"ScreenMarkKind"},"from":{"$ref":"ScreenSpot"},"to":{"$ref":"ScreenSpot"},"label":{"type":["string"],"minLength":1,"maxLength":24}},"required":["kind","from","to"]}',
  ScreenMarkKind:
    '{"type":["string"],"enum":["circle","box","underline","arrow","bracket"]}',
  ScreenReply:
    '{"type":["object"],"additionalProperties":false,"properties":{"tried":{"type":["boolean"]}},"required":[]}',
  ScreenSpot:
    '{"type":["object"],"additionalProperties":false,"properties":{"x":{"type":["integer"],"minimum":0,"maximum":1000},"y":{"type":["integer"],"minimum":0,"maximum":1000}},"required":["x","y"]}',
  ScreenTrips:
    '{"type":["object"],"additionalProperties":false,"properties":{"title":{"type":["string"],"minLength":1,"maxLength":40},"rows":{"type":["array"],"minItems":1,"maxItems":4,"items":{"$ref":"TripRow"}},"source":{"type":["string"],"minLength":1,"maxLength":60}},"required":["title","rows","source"]}',
  ServerHealthResult:
    '{"type":["object"],"additionalProperties":false,"required":["ok","runtimeStatus","uptimeMs"],"properties":{"ok":{"type":["boolean"]},"runtimeStatus":{"$ref":"GatewayRuntimeStatus"},"uptimeMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"webhook":{"$ref":"WebhookStatus"}}}',
  TabKind:
    '{"type":["string"],"enum":["page","session","artifact","view","browser","terminal","artifacts","sessions","newSession"]}',
  TerminalId:
    '{"type":["string"],"minLength":34,"maxLength":34,"pattern":"^t_[0-9a-f]{32}$"}',
  TerminalListed:
    '{"type":["object"],"additionalProperties":false,"properties":{"terminals":{"type":["array"],"maxItems":64,"items":{"$ref":"TerminalSummary"}}},"required":["terminals"]}',
  TerminalOutput:
    '{"type":["object"],"additionalProperties":false,"properties":{"terminalId":{"$ref":"TerminalId"},"viewId":{"$ref":"TerminalViewId"},"message":{"type":["string"],"minLength":2,"maxLength":60000,"x-utf8MaxBytes":60000}},"required":["terminalId","viewId","message"]}',
  TerminalProgramStatus:
    '{"type":["object"],"additionalProperties":false,"properties":{"state":{"type":["string"],"enum":["idle","working","done","blocked","error"]},"kind":{"type":["string"],"enum":["permission","question","auth"]},"progress":{"type":["integer"],"minimum":0,"maximum":100},"app":{"type":["string"],"minLength":1,"maxLength":32},"title":{"type":["string"],"minLength":1,"maxLength":192,"x-utf8MaxBytes":192},"msg":{"type":["string"],"minLength":1,"maxLength":2048,"x-utf8MaxBytes":2048},"updatedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["state","updatedAtMs"]}',
  TerminalResumeRule:
    '{"type":["object"],"additionalProperties":false,"properties":{"program":{"type":["string"],"minLength":1,"maxLength":1024,"x-utf8MaxBytes":1024},"folder":{"type":["string"],"minLength":1,"maxLength":1024,"x-utf8MaxBytes":1024},"args":{"type":["array"],"maxItems":16,"items":{"type":["string"],"maxLength":1024,"x-utf8MaxBytes":1024}},"action":{"type":["string"],"enum":["allow","never"]}},"required":["program","action"]}',
  TerminalResumeState:
    '{"type":["object"],"additionalProperties":false,"properties":{"settings":{"$ref":"TerminalsSetResumeSettingsParams"},"saved":{"type":["array"],"maxItems":64,"items":{"$ref":"TerminalSavedProgram"}},"more":{"type":["boolean"]}},"required":["settings","saved","more"]}',
  TerminalSavedProgram:
    '{"type":["object"],"additionalProperties":false,"properties":{"terminalId":{"$ref":"TerminalId"},"title":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"command":{"type":["string"],"minLength":1,"maxLength":16384,"x-utf8MaxBytes":16384},"folder":{"type":["string"],"minLength":1,"maxLength":4096,"x-utf8MaxBytes":4096},"savedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"comesBack":{"type":["boolean"]},"open":{"type":["boolean"]}},"required":["terminalId","title","command","savedAtMs","comesBack","open"]}',
  TerminalSummary:
    '{"type":["object"],"additionalProperties":false,"properties":{"terminalId":{"$ref":"TerminalId"},"title":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"kind":{"type":["string"],"enum":["shell","run"]},"projectId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"sessionId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"ofRequestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"folder":{"type":["string"],"minLength":1,"maxLength":4096,"x-utf8MaxBytes":4096},"shell":{"type":["string"],"minLength":1,"maxLength":4096,"x-utf8MaxBytes":4096},"runsOn":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"startedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"state":{"type":["string"],"enum":["running","exited"]},"exitStatus":{"type":["integer"],"minimum":-2147483648,"maximum":2147483647},"endedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"programStatus":{"$ref":"TerminalProgramStatus"},"resumeCommand":{"type":["string"],"minLength":1,"maxLength":16384,"x-utf8MaxBytes":16384},"resumedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["terminalId","title","kind","ofRequestId","folder","shell","runsOn","startedAtMs","state"]}',
  TerminalViewId:
    '{"type":["string"],"minLength":1,"maxLength":64,"pattern":"^[A-Za-z0-9_-]+$"}',
  TerminalsGetTextResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"start":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"lines":{"type":["array"],"maxItems":500,"items":{"type":["string"]}},"total":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["start","lines","total"]}',
  TerminalsListResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"items":{"type":["array"],"maxItems":64,"items":{"$ref":"TerminalSummary"}}},"required":["items"]}',
  TerminalsOpenResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"terminal":{"$ref":"TerminalSummary"}},"required":["terminal"]}',
  TerminalsSetResumeSettingsParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"enabled":{"type":["boolean"]},"rules":{"type":["array"],"maxItems":64,"items":{"$ref":"TerminalResumeRule"}}},"required":["enabled","rules"]}',
  TripRow:
    '{"type":["object"],"additionalProperties":false,"properties":{"line":{"type":["string"],"minLength":1,"maxLength":5},"color":{"type":["string"],"minLength":7,"maxLength":7,"pattern":"^#[0-9a-fA-F]{6}$"},"letters":{"$ref":"LineLetters"},"text":{"type":["string"],"minLength":1,"maxLength":32},"time":{"type":["string"],"minLength":1,"maxLength":8},"note":{"type":["string"],"minLength":1,"maxLength":8}},"required":["line","color","text"]}',
  WebhookNativeMutations:
    '{"type":["string"],"enum":["available","temporarily-unavailable","stopped"]}',
  WebhookPendingOutcome: '{"type":["string"],"enum":["none","unposted","response"]}',
  WebhookRefusal:
    '{"type":["string"],"enum":["preparation-busy","preparation-unavailable","preparation-timed-out","destination-refused","admission-unavailable","source-unavailable"]}',
  WebhookStatus:
    '{"type":["object"],"additionalProperties":false,"required":["pendingOutcome","nativeMutations"],"properties":{"pendingOutcome":{"$ref":"WebhookPendingOutcome"},"nativeMutations":{"$ref":"WebhookNativeMutations"},"lastRefusal":{"$ref":"WebhookRefusal"}}}',
  WindowAnswerResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"settled":{"type":["boolean"]}},"required":["settled"]}',
  WindowAnswerScreenResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"settled":{"type":["boolean"]}},"required":["settled"]}',
  WindowAsk:
    '{"type":["object"],"additionalProperties":false,"properties":{"windowId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"commandId":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"action":{"$ref":"WorkspaceAction"}},"required":["windowId","commandId","action"]}',
  WindowOpenTabResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"opens":{"type":["array"],"minItems":1,"maxItems":9,"items":{"$ref":"TabKind"}}},"required":["opens"]}',
  WindowPublishResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"revision":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"applied":{"type":["boolean"]}},"required":["revision","applied"]}',
  WindowShowResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"kind":{"$ref":"ReferenceKind"},"sessionId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"}},"required":["kind","sessionId"]}',
  WorkspaceAction:
    '{"type":["object"],"additionalProperties":false,"properties":{"kind":{"$ref":"WorkspaceActionKind"},"open":{"type":["boolean"]},"view":{"$ref":"WorkspaceView"},"widget":{"$ref":"WorkspaceWidget"},"sessionId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"place":{"$ref":"WorkspaceOpenPlace"}},"required":["kind"]}',
  WorkspaceActionKind:
    '{"type":["string"],"enum":["sidebar","session_list","panel","panel_tab","show","open_session","focus_pane","close_pane"]}',
  WorkspaceArrangement: '{"type":["string"],"enum":["columns","sidebar"]}',
  WorkspaceColumn:
    '{"type":["object"],"additionalProperties":false,"properties":{"widthPercent":{"type":["integer"],"minimum":0,"maximum":100},"panes":{"type":["array"],"minItems":1,"maxItems":8,"items":{"$ref":"WorkspacePane"}}},"required":["widthPercent","panes"]}',
  WorkspaceControlResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"windowId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"revision":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"changed":{"type":["boolean"]}},"required":["windowId","revision","changed"]}',
  WorkspaceOpenPlace: '{"type":["string"],"enum":["beside","right","below","here"]}',
  WorkspaceOpenWindow:
    '{"type":["object"],"additionalProperties":false,"properties":{"windowId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"revision":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"window":{"$ref":"WorkspaceWindow"}},"required":["windowId","revision","window"]}',
  WorkspacePane:
    '{"type":["object"],"additionalProperties":false,"properties":{"heightPercent":{"type":["integer"],"minimum":0,"maximum":100},"focused":{"type":["boolean"]},"item":{"$ref":"WorkspacePaneItem"}},"required":["heightPercent","focused","item"]}',
  WorkspacePaneItem:
    '{"type":["object"],"additionalProperties":false,"properties":{"kind":{"$ref":"WorkspacePaneKind"},"sessionId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"widget":{"$ref":"WorkspaceWidget"},"plugin":{"$ref":"WorkspacePluginView"}},"required":["kind"]}',
  WorkspacePaneKind:
    '{"type":["string"],"enum":["session","draft","widget","terminal","plugin"]}',
  WorkspacePanel:
    '{"type":["object"],"additionalProperties":false,"properties":{"open":{"type":["boolean"]},"tabs":{"type":["array"],"minItems":0,"maxItems":16,"items":{"$ref":"WorkspaceWidget"}},"front":{"$ref":"WorkspaceWidget"}},"required":["open","tabs"]}',
  WorkspacePluginView:
    '{"type":["object"],"additionalProperties":false,"properties":{"pluginId":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64,"pattern":"^[a-z0-9][a-z0-9_-]*$"},"view":{"type":["string"],"minLength":1,"maxLength":32,"x-utf8MaxBytes":32,"pattern":"^[a-z0-9][a-z0-9_-]*$"}},"required":["pluginId","view"]}',
  WorkspaceReadResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"windows":{"type":["array"],"items":{"$ref":"WorkspaceOpenWindow"}},"complete":{"type":["boolean"]}},"required":["windows","complete"]}',
  WorkspaceShowing: '{"type":["string"],"enum":["panes","agents","widget"]}',
  WorkspaceView: '{"type":["string"],"enum":["panes","agents"]}',
  WorkspaceWidget:
    '{"type":["object"],"additionalProperties":false,"properties":{"plugin":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"id":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256}},"required":["plugin","id"]}',
  WorkspaceWindow:
    '{"type":["object"],"additionalProperties":false,"properties":{"arrangement":{"$ref":"WorkspaceArrangement"},"sidebar":{"type":["boolean"]},"sessionList":{"type":["boolean"]},"showing":{"$ref":"WorkspaceShowing"},"widget":{"$ref":"WorkspaceWidget"},"panel":{"$ref":"WorkspacePanel"},"columns":{"type":["array"],"minItems":1,"maxItems":8,"items":{"$ref":"WorkspaceColumn"}}},"required":["arrangement","sidebar","sessionList","showing","panel","columns"]}',
}
export const areaEventPayloads: Readonly<Record<string, readonly string[] | null>> = {
  "follows.changed": ["FollowsChanged"],
  "follows.ended": ["FollowsEnded"],
  "window.asked": ["WindowAsk"],
  "window.screenAsked": ["ScreenAsk"],
  "window.screenEnded": ["ScreenEnded"],
  "terminals.outputAdded": ["TerminalOutput"],
  "terminals.listChanged": ["TerminalListed"],
}
export const areaMethodResults: Readonly<Record<string, readonly string[]>> = {
  "connection.authenticate": ["ConnectionReady"],
  "connection.get": ["ConnectionReady"],
  "connection.refresh": ["ConnectionReady"],
  "gateway.getHealth": ["ServerHealthResult"],
  "gateway.getReach": ["GatewayGetReachResult"],
  "gateway.getActivity": ["GatewayGetActivityResult"],
  "gateway.drain": ["GatewayDrainResult"],
  "gateway.reopen": ["EmptyResult"],
  "window.openTab": ["WindowOpenTabResult"],
  "window.show": ["WindowShowResult"],
  "follows.stop": ["EmptyResult"],
  "gateway.setAutoContinue": ["GatewaySetAutoContinueResult"],
  "window.publish": ["WindowPublishResult"],
  "window.answer": ["WindowAnswerResult"],
  "window.answerScreen": ["WindowAnswerScreenResult"],
  "window.get": ["WorkspaceReadResult"],
  "window.arrange": ["WorkspaceControlResult"],
  "window.closePane": ["WorkspaceControlResult"],
  "previews.open": ["PreviewOpenResult"],
  "terminals.open": ["TerminalsOpenResult"],
  "terminals.list": ["TerminalsListResult"],
  "terminals.attach": ["EmptyResult"],
  "terminals.focus": ["EmptyResult"],
  "terminals.fit": ["EmptyResult"],
  "terminals.detach": ["EmptyResult"],
  "terminals.write": ["EmptyResult"],
  "terminals.getHistory": ["EmptyResult"],
  "terminals.getText": ["TerminalsGetTextResult"],
  "terminals.close": ["EmptyResult"],
  "terminals.rename": ["EmptyResult"],
  "terminals.getResumeSettings": ["TerminalResumeState"],
  "terminals.setResumeSettings": ["TerminalResumeState"],
  "terminals.deleteSaved": ["TerminalResumeState"],
  "localPages.request": ["LocalPagesRequestResult"],
  "localPages.read": ["LocalPagesReadResult"],
  "window.publishBrowserPages": ["EmptyResult"],
  "browserPages.list": ["BrowserPagesListResult"],
  "bookmarks.list": ["BookmarksListResult"],
  "bookmarks.follow": ["EmptyResult"],
  "bookmarks.change": ["BookmarksChangeResult"],
  "reminders.list": ["RemindersListResult"],
  "reminders.follow": ["EmptyResult"],
  "reminders.set": ["RemindersSetResult"],
  "reminders.delete": ["RemindersDeleteResult"],
  "window.followAgentTabs": ["EmptyResult"],
}
export const areaMethodChanges = {
  "bookmarks.follow": "BookmarksFollowed",
  "reminders.follow": "RemindersFollowed",
  "window.followAgentTabs": "AgentTabsFollowed",
} as const
export const areaMethodErrors: Readonly<Record<string, readonly string[]>> = {
  "gateway.getHealth": [],
  "gateway.getReach": [],
  "gateway.getActivity": [],
  "gateway.drain": [],
  "gateway.reopen": [],
  "window.show": ["not_found"],
  "follows.stop": [],
  "gateway.setAutoContinue": [],
  "window.publish": [],
  "window.answer": [],
  "window.answerScreen": [],
  "window.get": [],
  "window.arrange": [
    "session_not_found",
    "window_unavailable",
    "window_busy",
    "window_not_answering",
    "audit_unavailable",
    "session_not_listed",
    "not_on_screen",
    "tab_not_found",
    "no_session_list",
    "no_session_focused",
    "no_room",
    "covered",
  ],
  "window.closePane": [
    "session_not_found",
    "window_unavailable",
    "window_busy",
    "window_not_answering",
    "audit_unavailable",
    "session_not_listed",
    "not_on_screen",
    "tab_not_found",
    "no_session_list",
    "no_session_focused",
    "no_room",
    "covered",
  ],
  "previews.open": [
    "preview_unavailable",
    "preview_service_unavailable",
    "preview_limit",
  ],
  "terminals.open": [
    "project_not_found",
    "session_not_found",
    "terminal_folder_missing",
    "terminal_limit_reached",
    "terminal_start_failed",
    "terminal_not_found",
  ],
  "terminals.list": [],
  "terminals.attach": ["terminal_not_found", "terminal_limit_reached"],
  "terminals.focus": ["terminal_not_found"],
  "terminals.fit": ["terminal_not_found"],
  "terminals.detach": ["terminal_not_found"],
  "terminals.write": ["terminal_not_found"],
  "terminals.getHistory": ["terminal_not_found"],
  "terminals.getText": ["terminal_not_found", "terminal_limit_reached"],
  "terminals.close": ["terminal_not_found", "terminal_resume_unavailable"],
  "terminals.rename": [
    "terminal_not_found",
    "terminal_closing",
    "terminal_resume_unavailable",
  ],
  "terminals.getResumeSettings": [],
  "terminals.setResumeSettings": [
    "terminal_resume_unavailable",
    "terminal_resume_rule_limit_reached",
    "terminal_resume_rule_invalid",
  ],
  "terminals.deleteSaved": ["terminal_not_found", "terminal_resume_unavailable"],
  "localPages.request": [
    "project_not_found",
    "local_page_unreachable",
    "local_page_timeout",
    "local_page_port_refused",
  ],
  "localPages.read": ["local_page_answer_gone"],
  "window.publishBrowserPages": [],
  "browserPages.list": ["project_not_found"],
  "bookmarks.list": [],
  "bookmarks.follow": ["follow_limit_reached"],
  "bookmarks.change": [
    "bookmark_not_found",
    "bookmark_folder_not_found",
    "bookmark_place_gone",
    "bookmark_inside_itself",
    "bookmark_too_deep",
    "bookmark_id_taken",
    "bookmarks_full",
    "bookmark_folders_full",
  ],
  "reminders.list": [],
  "reminders.follow": ["follow_limit_reached"],
  "reminders.set": ["reminder_session_not_found", "reminders_full"],
  "reminders.delete": [],
  "window.followAgentTabs": ["follow_limit_reached"],
}
