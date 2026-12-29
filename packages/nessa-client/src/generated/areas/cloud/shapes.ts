/* eslint-disable */
/* Generated from protocol/product/v1.json and manifest.json. Do not edit. */
export type AreaShapeName =
  | "AccountApproval"
  | "AccountApprovalId"
  | "AccountDevice"
  | "AccountDeviceKind"
  | "AccountKeyChangeResult"
  | "AccountKeyListApprovalsResult"
  | "AccountKeyListDevicesResult"
  | "AccountKeyListUnlocksResult"
  | "AccountKeyRequest"
  | "AccountKeyState"
  | "AccountKeyStatus"
  | "AccountKeyUnlock"
  | "ArtifactCopy"
  | "ArtifactCopyState"
  | "CloudDeviceId"
  | "CloudLimitDetails"
  | "CloudLimitName"
  | "CloudReleaseId"
  | "CloudUsage"
  | "CloudUsageAmount"
  | "CopiesChangeResult"
  | "CopiesFindParams"
  | "CopiesFindResult"
  | "CopiesListComputersResult"
  | "CopiesListResult"
  | "CopiesReadResult"
  | "CopiesState"
  | "CopiesStatus"
  | "CopyComputer"
  | "CopyRow"
  | "DocChanged"
  | "DocEndReason"
  | "DocEnded"
  | "DocLiveId"
  | "DocPerson"
  | "DocPersonKind"
  | "DocPresence"
  | "DocsChangeResult"
  | "DocsGetPartResult"
  | "DocsGetPersonKeyResult"
  | "DocsJoinResult"
  | "DocsKeepResult"
  | "DocsSaveVersionResult"
  | "NessaCloudAccount"
  | "NessaCloudDeadLetter"
  | "NessaCloudDeadLetterReason"
  | "NessaCloudDeadLettersResult"
  | "NessaCloudDirectoryState"
  | "NessaCloudHookProvider"
  | "NessaCloudHookSummary"
  | "NessaCloudHooksListResult"
  | "NessaCloudHooksStreamState"
  | "NessaCloudSignInCause"
  | "NessaCloudSignInState"
  | "NessaCloudStatus"
  | "NessaCloudTier"
  | "Page"
  | "PageAccessFixed"
  | "PageAnyoneRole"
  | "PageArtifactResult"
  | "PageChangeResult"
  | "PageDraft"
  | "PageFirst"
  | "PageLive"
  | "PageLiveRelease"
  | "PageOptions"
  | "PagePerson"
  | "PagePersonId"
  | "PagePersonResult"
  | "PagePersonState"
  | "PageRelease"
  | "PageRole"
  | "PageSave"
  | "PageSaveId"
  | "PageState"
  | "PageSummary"
  | "PageVisitDay"
  | "PagesDeleteResult"
  | "PagesFindByArtifactResult"
  | "PagesGetResult"
  | "PagesGetStandingResult"
  | "PagesListPeopleResult"
  | "PagesListReleasesResult"
  | "PagesListResult"
  | "PagesListSavesResult"
  | "PagesListVisitsResult"
  | "PagesRemovePersonResult"
  | "PagesRestoreSaveResult"
  | "PublishingPausedDetails"
  | "WebhooksCreateResult"
export const areaShapeSources: Readonly<Record<AreaShapeName, string>> = {
  AccountApproval:
    '{"type":["object"],"additionalProperties":false,"properties":{"approvalId":{"$ref":"AccountApprovalId"},"deviceName":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64},"kind":{"$ref":"AccountDeviceKind"},"number":{"type":["string"],"minLength":6,"maxLength":6,"pattern":"^[0-9]{6}$"},"askedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"expiresAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["approvalId","deviceName","kind","number","askedAtMs","expiresAtMs"]}',
  AccountApprovalId:
    '{"type":["string"],"minLength":1,"maxLength":64,"pattern":"^[A-Za-z0-9_-]+$"}',
  AccountDevice:
    '{"type":["object"],"additionalProperties":false,"properties":{"deviceId":{"$ref":"CloudDeviceId"},"name":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64},"kind":{"$ref":"AccountDeviceKind"},"thisDevice":{"type":["boolean"]},"opens":{"type":["boolean"]},"letInByNessaAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"signedIn":{"type":["boolean"]}},"required":["deviceId","name","kind","thisDevice","signedIn"]}',
  AccountDeviceKind: '{"type":["string"],"enum":["computer","phone","browser"]}',
  AccountKeyChangeResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"status":{"$ref":"AccountKeyStatus"}},"required":["requestId","status"]}',
  AccountKeyListApprovalsResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"items":{"type":["array"],"maxItems":50,"items":{"$ref":"AccountApproval"}},"next":{"$ref":"ListCursor"},"numberPending":{"type":["boolean"]}},"required":["items"]}',
  AccountKeyListDevicesResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"items":{"type":["array"],"maxItems":50,"items":{"$ref":"AccountDevice"}},"next":{"$ref":"ListCursor"}},"required":["items"]}',
  AccountKeyListUnlocksResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"items":{"type":["array"],"maxItems":50,"items":{"$ref":"AccountKeyUnlock"}},"next":{"$ref":"ListCursor"}},"required":["items"]}',
  AccountKeyRequest:
    '{"type":["object"],"additionalProperties":false,"properties":{"approvalId":{"$ref":"AccountApprovalId"},"number":{"type":["string"],"minLength":6,"maxLength":6,"pattern":"^[0-9]{6}$"},"confirmed":{"type":["boolean"]},"expiresAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["approvalId","confirmed","expiresAtMs"]}',
  AccountKeyState:
    '{"type":["string"],"enum":["none","missing","waiting","ready","changing","replaced"]}',
  AccountKeyStatus:
    '{"type":["object"],"additionalProperties":false,"properties":{"state":{"$ref":"AccountKeyState"},"serverAccess":{"type":["boolean"]},"nessaHelps":{"type":["boolean"]},"request":{"$ref":"AccountKeyRequest"},"version":{"type":["integer"],"minimum":1,"maximum":4294967295},"newCodeWaiting":{"type":["boolean"]}},"required":["state","serverAccess"]}',
  AccountKeyUnlock:
    '{"type":["object"],"additionalProperties":false,"properties":{"atMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"what":{"type":["string"],"minLength":1,"maxLength":255,"x-utf8MaxBytes":255},"task":{"type":["string"],"minLength":1,"maxLength":255,"x-utf8MaxBytes":255},"allowed":{"type":["boolean"]}},"required":["atMs","what","task","allowed"]}',
  ArtifactCopy:
    '{"type":["object"],"additionalProperties":false,"properties":{"artifactId":{"$ref":"ArtifactId"},"state":{"$ref":"ArtifactCopyState"}},"required":["artifactId","state"]}',
  ArtifactCopyState:
    '{"type":["string"],"enum":["off","only_here","waiting","copied","failed","not_copyable"]}',
  CloudDeviceId:
    '{"type":["string"],"minLength":39,"maxLength":39,"pattern":"^device_[0-9a-f]{32}$"}',
  CloudLimitDetails:
    '{"type":["object"],"additionalProperties":false,"properties":{"limit":{"$ref":"CloudLimitName"},"allowed":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"used":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"tierHelps":{"type":["boolean"]},"whileNew":{"type":["boolean"]},"resetsAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["limit","allowed","used","tierHelps","whileNew"]}',
  CloudLimitName:
    '{"type":["string"],"enum":["stored_bytes","pages","live_bytes","people_at_once","publishes_per_day","page_opens_per_day","live_seconds_per_month","devices","webhook_addresses"]}',
  CloudReleaseId:
    '{"type":["string"],"minLength":40,"maxLength":40,"pattern":"^release_[0-9a-f]{32}$"}',
  CloudUsage:
    '{"type":["object"],"additionalProperties":false,"properties":{"account":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128},"username":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64},"needsUsername":{"type":["boolean"]},"tier":{"$ref":"NessaCloudTier"},"publishing":{"type":["string"],"enum":["allowed","paused"]},"pages":{"$ref":"CloudUsageAmount"},"liveSeconds":{"$ref":"CloudUsageAmount"},"storedBytes":{"$ref":"CloudUsageAmount"},"publishesToday":{"$ref":"CloudUsageAmount"},"liveBytes":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"pageBytes":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"readAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["account","needsUsername","tier","publishing","pages","liveSeconds","storedBytes","publishesToday","liveBytes","pageBytes","readAtMs"]}',
  CloudUsageAmount:
    '{"type":["object"],"additionalProperties":false,"properties":{"used":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"limit":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["used"]}',
  CopiesChangeResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"status":{"$ref":"CopiesStatus"}},"required":["requestId","status"]}',
  CopiesFindParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"artifactIds":{"type":["array"],"minItems":1,"maxItems":100,"uniqueItems":true,"items":{"$ref":"ArtifactId"}}},"required":["artifactIds"]}',
  CopiesFindResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"copies":{"type":["array"],"maxItems":100,"items":{"$ref":"ArtifactCopy"}}},"required":["copies"]}',
  CopiesListComputersResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"items":{"type":["array"],"maxItems":50,"items":{"$ref":"CopyComputer"}},"next":{"$ref":"ListCursor"}},"required":["items"]}',
  CopiesListResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"items":{"type":["array"],"maxItems":50,"items":{"$ref":"CopyRow"}},"unreadable":{"type":["integer"],"minimum":0,"maximum":50},"next":{"$ref":"ListCursor"}},"required":["items","unreadable"]}',
  CopiesReadResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"data":{"type":["string"],"minLength":0,"maxLength":43692}},"required":["data"]}',
  CopiesState:
    '{"type":["string"],"enum":["off","starting","copying","up_to_date","waiting","full","stopping"]}',
  CopiesStatus:
    '{"type":["object"],"additionalProperties":false,"properties":{"state":{"$ref":"CopiesState"},"waiting":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"copied":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"onlyHere":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"failed":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"lastCopiedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["state","waiting","copied","onlyHere","failed"]}',
  CopyComputer:
    '{"type":["object"],"additionalProperties":false,"properties":{"computerId":{"$ref":"CloudDeviceId"},"name":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64},"copies":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"lastCopiedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["computerId","name","copies"]}',
  CopyRow:
    '{"type":["object"],"additionalProperties":false,"properties":{"artifactId":{"$ref":"ArtifactId"},"name":{"type":["string"],"minLength":1,"maxLength":255,"x-utf8MaxBytes":255,"pattern":"^[^\\\\u0000-\\\\u001f\\\\u007f/]+$"},"mediaType":{"type":["string"],"minLength":3,"maxLength":127,"x-utf8MaxBytes":127},"kind":{"$ref":"ArtifactKind"},"size":{"type":["integer"],"minimum":0,"maximum":67108864},"version":{"$ref":"ArtifactVersion"},"recordedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"copiedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["artifactId","name","mediaType","kind","size","version","recordedAtMs","copiedAtMs"]}',
  DocChanged:
    '{"type":["object"],"additionalProperties":false,"properties":{"liveId":{"$ref":"DocLiveId"},"seq":{"type":["integer"],"minimum":1,"maximum":9007199254740991},"data":{"type":["string"],"minLength":0,"maxLength":43692},"more":{"type":["boolean"]},"by":{"$ref":"DocPerson"}},"required":["liveId","seq","data","by"]}',
  DocEndReason: '{"type":["string"],"enum":["access_ended","removed","behind","reload"]}',
  DocEnded:
    '{"type":["object"],"additionalProperties":false,"properties":{"liveId":{"$ref":"DocLiveId"},"reason":{"$ref":"DocEndReason"}},"required":["liveId","reason"]}',
  DocLiveId:
    '{"type":["string"],"minLength":32,"maxLength":32,"pattern":"^[0-9a-f]{32}$"}',
  DocPerson:
    '{"type":["object"],"additionalProperties":false,"properties":{"kind":{"$ref":"DocPersonKind"},"name":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":256},"person":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256}},"required":["kind","name"]}',
  DocPersonKind: '{"type":["string"],"enum":["person","agent","invited","guest"]}',
  DocPresence:
    '{"type":["object"],"additionalProperties":false,"properties":{"liveId":{"$ref":"DocLiveId"},"writerId":{"type":["integer"],"minimum":0,"maximum":4294967295},"by":{"$ref":"DocPerson"},"here":{"type":["boolean"]},"data":{"type":["string"],"minLength":0,"maxLength":1368}},"required":["liveId","writerId","by","here"]}',
  DocsChangeResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"seq":{"type":["integer"],"minimum":1,"maximum":9007199254740991}},"required":[]}',
  DocsGetPartResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"data":{"type":["string"],"minLength":0,"maxLength":43692}},"required":["data"]}',
  DocsGetPersonKeyResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"key":{"type":["string"],"minLength":44,"maxLength":44}},"required":["key"]}',
  DocsJoinResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"liveId":{"$ref":"DocLiveId"},"writerId":{"type":["integer"],"minimum":0,"maximum":4294967295},"canWrite":{"type":["boolean"]},"head":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"parts":{"type":["integer"],"minimum":0,"maximum":512}},"required":["liveId","writerId","canWrite","head","parts"]}',
  DocsKeepResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"canWrite":{"type":["boolean"]},"writers":{"type":["array"],"maxItems":8,"items":{"type":["integer"],"minimum":0,"maximum":4294967295}}},"required":["canWrite","writers"]}',
  DocsSaveVersionResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"version":{"$ref":"ArtifactVersion"}},"required":["version"]}',
  NessaCloudAccount:
    '{"type":["object"],"additionalProperties":false,"required":["account"],"properties":{"account":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128},"name":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"email":{"type":["string"],"minLength":1,"maxLength":320,"x-utf8MaxBytes":320}}}',
  NessaCloudDeadLetter:
    '{"type":["object"],"additionalProperties":false,"required":["deadLetterId","count","atSeconds","reason"],"properties":{"deadLetterId":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64},"hookId":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64},"hookLabel":{"type":["string"],"minLength":1,"maxLength":80,"x-utf8MaxBytes":80},"provider":{"$ref":"NessaCloudHookProvider"},"sessionId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"count":{"type":["integer"],"minimum":1,"maximum":9007199254740991},"atSeconds":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"reason":{"$ref":"NessaCloudDeadLetterReason"}}}',
  NessaCloudDeadLetterReason:
    '{"type":["string"],"enum":["given_up","unknown_hook","cannot_be_opened","unreadable","no_signing_secret","missing_signature","duplicate_signature","invalid_signature","stale_timestamp","budget_exceeded","unauthorized_creator","session_unavailable","turn_refused","turn_unconfirmed","event_id_reused"]}',
  NessaCloudDeadLettersResult:
    '{"type":["object"],"additionalProperties":false,"required":["items"],"properties":{"items":{"type":["array"],"maxItems":64,"items":{"$ref":"NessaCloudDeadLetter"}}}}',
  NessaCloudDirectoryState:
    '{"type":["object"],"additionalProperties":false,"required":["state"],"properties":{"state":{"type":["string"],"enum":["listed","notListed"]},"listedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"reason":{"type":["string"],"enum":["linkingOff","noRelay","failed","pending"]}}}',
  NessaCloudHookProvider:
    '{"type":["string"],"enum":["github","github_app","linear","stripe","sentry","custom"]}',
  NessaCloudHookSummary:
    '{"type":["object"],"additionalProperties":false,"required":["hookId","label","provider","sessionId","url","createdAtSeconds","deliveredCount","needsSigningSecret"],"properties":{"hookId":{"type":["string"],"minLength":5,"maxLength":64,"x-utf8MaxBytes":64},"label":{"type":["string"],"minLength":1,"maxLength":80,"x-utf8MaxBytes":80},"provider":{"$ref":"NessaCloudHookProvider"},"sessionId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"url":{"type":["string"],"minLength":1,"maxLength":512,"x-utf8MaxBytes":512},"createdAtSeconds":{"type":["integer"],"minimum":1,"maximum":9007199254740991},"lastDeliveredAtSeconds":{"type":["integer"],"minimum":1,"maximum":9007199254740991},"deliveredCount":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"needsSigningSecret":{"type":["boolean"]}}}',
  NessaCloudHooksListResult:
    '{"type":["object"],"additionalProperties":false,"required":["state","streamState","items"],"properties":{"state":{"type":["string"],"enum":["locked","disconnected","connected"]},"streamState":{"$ref":"NessaCloudHooksStreamState"},"items":{"type":["array"],"maxItems":20,"items":{"$ref":"NessaCloudHookSummary"}}}}',
  NessaCloudHooksStreamState:
    '{"type":["string"],"enum":["idle","connecting","live","reconnecting"]}',
  NessaCloudSignInCause:
    '{"type":["string"],"enum":["denied","expired","rejected","vault_locked","nessa_cloud_unreachable","signed_out_by_nessa_cloud","nessa_cloud_storage_unavailable","nessa_cloud_audit_unavailable"]}',
  NessaCloudSignInState:
    '{"type":["object"],"additionalProperties":false,"required":["state"],"properties":{"state":{"type":["string"],"enum":["waiting","failed"]},"url":{"type":["string"],"minLength":1,"maxLength":4096,"x-utf8MaxBytes":4096},"cause":{"$ref":"NessaCloudSignInCause"},"runId":{"type":["string"],"pattern":"^[0-9A-HJKMNP-TV-Z]{12}$"}}}',
  NessaCloudStatus:
    '{"type":["object"],"additionalProperties":false,"required":["state"],"properties":{"state":{"type":["string"],"enum":["locked","disconnected","connected"]},"account":{"$ref":"NessaCloudAccount"},"signIn":{"$ref":"NessaCloudSignInState"},"directory":{"$ref":"NessaCloudDirectoryState"}}}',
  NessaCloudTier: '{"type":["string"],"enum":["free","pro","max","custom"]}',
  Page: '{"type":["object"],"additionalProperties":false,"properties":{"summary":{"$ref":"PageSummary"},"options":{"$ref":"PageOptions"},"live":{"$ref":"PageLive"},"badge":{"type":["boolean"]},"serverUnlock":{"type":["boolean"]},"accessFixed":{"$ref":"PageAccessFixed"},"draft":{"$ref":"PageDraft"}},"required":["summary","options","live","badge"]}',
  PageAccessFixed: '{"type":["string"],"enum":["shared_content"]}',
  PageAnyoneRole: '{"type":["string"],"enum":["edit","comment","view"]}',
  PageArtifactResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"artifactId":{"$ref":"ArtifactId"},"version":{"$ref":"ArtifactVersion"},"release":{"$ref":"CloudReleaseId"}},"required":["requestId","artifactId","version","release"]}',
  PageChangeResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"page":{"$ref":"Page"}},"required":["requestId","page"]}',
  PageDraft:
    '{"type":["object"],"additionalProperties":false,"properties":{"release":{"$ref":"CloudReleaseId"},"url":{"type":["string"],"minLength":1,"maxLength":1024,"x-utf8MaxBytes":1024,"pattern":"^https?://[^\\\\s\\"\\\\\\\\<>\\\\u0000-\\\\u001f\\\\u007f]+$"},"artifactId":{"$ref":"ArtifactId"},"artifactVersion":{"$ref":"ArtifactVersion"},"by":{"type":["string"],"minLength":1,"maxLength":200,"x-utf8MaxBytes":200},"atMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"hasLive":{"type":["boolean"]}},"required":["release","url","atMs","hasLive"]}',
  PageFirst:
    '{"type":["object"],"additionalProperties":false,"properties":{"name":{"type":["string"],"minLength":1,"maxLength":30,"pattern":"^[a-z0-9]+(-[a-z0-9]+)*$"},"access":{"$ref":"PageAccess"},"options":{"$ref":"PageOptions"},"together":{"type":["boolean"]},"anyone":{"$ref":"PageAnyoneRole"}},"required":["access","options","together"]}',
  PageLive:
    '{"type":["object"],"additionalProperties":false,"properties":{"together":{"type":["boolean"]},"anyone":{"$ref":"PageAnyoneRole"},"revision":{"type":["integer"],"minimum":1,"maximum":9007199254740991}},"required":["together","revision"]}',
  PageLiveRelease:
    '{"type":["object"],"additionalProperties":false,"properties":{"release":{"$ref":"CloudReleaseId"},"personId":{"$ref":"PagePersonId"},"by":{"type":["string"],"minLength":1,"maxLength":200,"x-utf8MaxBytes":200},"atMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["release"]}',
  PageOptions:
    '{"type":["object"],"additionalProperties":false,"properties":{"copies":{"type":["boolean"]},"searchable":{"type":["boolean"]}},"required":["copies","searchable"]}',
  PagePerson:
    '{"type":["object"],"additionalProperties":false,"properties":{"personId":{"$ref":"PagePersonId"},"name":{"type":["string"],"minLength":1,"maxLength":320,"x-utf8MaxBytes":320},"email":{"type":["string"],"minLength":1,"maxLength":320,"x-utf8MaxBytes":320},"role":{"$ref":"PageRole"},"state":{"$ref":"PagePersonState"},"here":{"type":["boolean"]},"checkCode":{"type":["string"],"minLength":4,"maxLength":16,"pattern":"^[0-9 ]+$"},"revision":{"type":["integer"],"minimum":1,"maximum":9007199254740991}},"required":["personId","name","role","state","here","revision"]}',
  PagePersonId:
    '{"type":["string"],"minLength":39,"maxLength":39,"pattern":"^member_[0-9a-f]{32}$"}',
  PagePersonResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"person":{"$ref":"PagePerson"}},"required":["requestId","person"]}',
  PagePersonState: '{"type":["string"],"enum":["joined","invited","waiting_for_key"]}',
  PageRelease:
    '{"type":["object"],"additionalProperties":false,"properties":{"release":{"$ref":"CloudReleaseId"},"artifactVersion":{"$ref":"ArtifactVersion"},"note":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"by":{"type":["string"],"minLength":1,"maxLength":200,"x-utf8MaxBytes":200},"atMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"lastLiveAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"live":{"type":["boolean"]}},"required":["release","atMs","live"]}',
  PageRole: '{"type":["string"],"enum":["owner","build","edit","comment","view"]}',
  PageSave:
    '{"type":["object"],"additionalProperties":false,"properties":{"saveId":{"$ref":"PageSaveId"},"atMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"by":{"type":["string"],"minLength":1,"maxLength":200,"x-utf8MaxBytes":200}},"required":["saveId","atMs"]}',
  PageSaveId:
    '{"type":["string"],"minLength":37,"maxLength":37,"pattern":"^save_[0-9a-f]{32}$"}',
  PageState: '{"type":["string"],"enum":["unpublished","live","down","stopped"]}',
  PageSummary:
    '{"type":["object"],"additionalProperties":false,"properties":{"pageId":{"$ref":"CloudPageId"},"artifactId":{"$ref":"ArtifactId"},"kind":{"$ref":"PageKind"},"title":{"type":["string"],"minLength":1,"maxLength":255,"x-utf8MaxBytes":255},"url":{"type":["string"],"minLength":1,"maxLength":1024,"x-utf8MaxBytes":1024,"pattern":"^https?://[^\\\\s\\"\\\\\\\\<>\\\\u0000-\\\\u001f\\\\u007f]+$"},"link":{"type":["string"],"minLength":1,"maxLength":1024,"x-utf8MaxBytes":1024,"pattern":"^https?://[^\\\\s\\"\\\\\\\\<>\\\\u0000-\\\\u001f\\\\u007f]+$"},"state":{"$ref":"PageState"},"access":{"$ref":"PageAccess"},"role":{"$ref":"PageRole"},"release":{"$ref":"CloudReleaseId"},"artifactVersion":{"$ref":"ArtifactVersion"},"publishedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"revision":{"type":["integer"],"minimum":1,"maximum":9007199254740991},"seen":{"type":["integer"],"minimum":1,"maximum":9007199254740991}},"required":["pageId","kind","title","url","state","access","role","revision","seen"]}',
  PageVisitDay:
    '{"type":["object"],"additionalProperties":false,"properties":{"day":{"type":["string"],"minLength":10,"maxLength":10,"pattern":"^[0-9]{4}-[0-9]{2}-[0-9]{2}$"},"visits":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["day","visits"]}',
  PagesDeleteResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"pageId":{"$ref":"CloudPageId"}},"required":["requestId","pageId"]}',
  PagesFindByArtifactResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"artifactId":{"$ref":"ArtifactId"},"page":{"$ref":"Page"}},"required":["artifactId"]}',
  PagesGetResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"page":{"$ref":"Page"}},"required":["page"]}',
  PagesGetStandingResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"pageId":{"$ref":"CloudPageId"},"seen":{"type":["integer"],"minimum":1,"maximum":9007199254740991},"artifactId":{"$ref":"ArtifactId"},"newest":{"$ref":"ArtifactVersion"},"hasLive":{"type":["boolean"]},"published":{"type":["boolean"]},"merging":{"$ref":"ArtifactVersion"},"live":{"$ref":"PageLiveRelease"},"you":{"$ref":"PagePersonId"}},"required":["pageId","seen","hasLive","published"]}',
  PagesListPeopleResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"items":{"type":["array"],"maxItems":50,"items":{"$ref":"PagePerson"}},"next":{"$ref":"ListCursor"}},"required":["items"]}',
  PagesListReleasesResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"items":{"type":["array"],"maxItems":50,"items":{"$ref":"PageRelease"}},"next":{"$ref":"ListCursor"}},"required":["items"]}',
  PagesListResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"items":{"type":["array"],"maxItems":50,"items":{"$ref":"PageSummary"}},"next":{"$ref":"ListCursor"}},"required":["items"]}',
  PagesListSavesResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"items":{"type":["array"],"maxItems":50,"items":{"$ref":"PageSave"}},"next":{"$ref":"ListCursor"}},"required":["items"]}',
  PagesListVisitsResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"items":{"type":["array"],"maxItems":50,"items":{"$ref":"PageVisitDay"}},"next":{"$ref":"ListCursor"}},"required":["items"]}',
  PagesRemovePersonResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"personId":{"$ref":"PagePersonId"}},"required":["requestId","personId"]}',
  PagesRestoreSaveResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"replaced":{"$ref":"PageSave"},"page":{"$ref":"Page"}},"required":["requestId","page"]}',
  PublishingPausedDetails:
    '{"type":["object"],"additionalProperties":false,"properties":{"forEveryone":{"type":["boolean"]}},"required":["forEveryone"]}',
  WebhooksCreateResult:
    '{"type":["object"],"additionalProperties":false,"required":["hook","signatureHeader"],"properties":{"hook":{"$ref":"NessaCloudHookSummary"},"signingSecret":{"type":["string"],"minLength":64,"maxLength":64,"x-utf8MaxBytes":64},"signatureHeader":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64}}}',
}
export const areaEventPayloads: Readonly<Record<string, readonly string[] | null>> = {
  "docs.changed": ["DocChanged"],
  "docs.presenceChanged": ["DocPresence"],
  "docs.followEnded": ["DocEnded"],
}
export const areaEventNames = {
  DocsChanged: "docs.changed",
  DocsPresenceChanged: "docs.presenceChanged",
  DocsFollowEnded: "docs.followEnded",
} as const
export const areaMethodResults: Readonly<Record<string, readonly string[]>> = {
  "cloud.getStatus": ["NessaCloudStatus"],
  "cloud.signIn": ["NessaCloudStatus"],
  "cloud.cancelSignIn": ["NessaCloudStatus"],
  "cloud.disconnect": ["NessaCloudStatus"],
  "webhooks.list": ["NessaCloudHooksListResult"],
  "webhooks.create": ["WebhooksCreateResult"],
  "webhooks.setSigningSecret": ["NessaCloudHooksListResult"],
  "webhooks.revoke": ["NessaCloudHooksListResult"],
  "webhooks.listDeadLetters": ["NessaCloudDeadLettersResult"],
  "webhooks.removeDeadLetter": ["NessaCloudDeadLettersResult"],
  "docs.join": ["DocsJoinResult"],
  "docs.keep": ["DocsKeepResult"],
  "docs.getPersonKey": ["DocsGetPersonKeyResult"],
  "docs.getPart": ["DocsGetPartResult"],
  "docs.change": ["DocsChangeResult"],
  "docs.setPresence": ["EmptyResult"],
  "docs.saveVersion": ["DocsSaveVersionResult"],
  "docs.leave": ["EmptyResult"],
  "pages.list": ["PagesListResult"],
  "pages.findByArtifact": ["PagesFindByArtifactResult"],
  "pages.get": ["PagesGetResult"],
  "pages.listReleases": ["PagesListReleasesResult"],
  "pages.listSaves": ["PagesListSavesResult"],
  "pages.listVisits": ["PagesListVisitsResult"],
  "pages.publish": ["PageChangeResult"],
  "pages.restoreRelease": ["PageChangeResult"],
  "pages.restoreSave": ["PagesRestoreSaveResult"],
  "pages.setAccess": ["PageChangeResult"],
  "pages.replaceLink": ["PageChangeResult"],
  "pages.setOptions": ["PageChangeResult"],
  "pages.setLive": ["PageChangeResult"],
  "pages.setServerUnlock": ["PageChangeResult"],
  "pages.unpublish": ["PageChangeResult"],
  "pages.delete": ["PagesDeleteResult"],
  "pages.invite": ["PagePersonResult"],
  "pages.setRole": ["PagePersonResult"],
  "pages.removePerson": ["PagesRemovePersonResult"],
  "pages.publishDraft": ["PageChangeResult"],
  "pages.closeDraft": ["PageChangeResult"],
  "pages.listPeople": ["PagesListPeopleResult"],
  "pages.copy": ["PageArtifactResult"],
  "pages.createArtifact": ["PageArtifactResult"],
  "pages.getStanding": ["PagesGetStandingResult"],
  "copies.getStatus": ["CopiesStatus"],
  "copies.set": ["CopiesChangeResult"],
  "copies.setArtifact": ["CopiesChangeResult"],
  "copies.listComputers": ["CopiesListComputersResult"],
  "copies.list": ["CopiesListResult"],
  "copies.find": ["CopiesFindResult"],
  "copies.read": ["CopiesReadResult"],
  "accountKey.getStatus": ["AccountKeyStatus"],
  "accountKey.create": ["AccountKeyChangeResult"],
  "accountKey.requestApproval": ["AccountKeyChangeResult"],
  "accountKey.confirmRequest": ["AccountKeyChangeResult"],
  "accountKey.cancelRequest": ["AccountKeyChangeResult"],
  "accountKey.listApprovals": ["AccountKeyListApprovalsResult"],
  "accountKey.approve": ["AccountKeyChangeResult"],
  "accountKey.deny": ["AccountKeyChangeResult"],
  "accountKey.recover": ["AccountKeyChangeResult"],
  "accountKey.recoverWithNessa": ["AccountKeyChangeResult"],
  "accountKey.listDevices": ["AccountKeyListDevicesResult"],
  "accountKey.removeDevice": ["AccountKeyChangeResult"],
  "accountKey.signOutDevice": ["AccountKeyChangeResult"],
  "accountKey.replaceCode": ["AccountKeyChangeResult"],
  "accountKey.acceptReplaced": ["AccountKeyChangeResult"],
  "accountKey.startOver": ["AccountKeyChangeResult"],
  "accountKey.setServerAccess": ["AccountKeyChangeResult"],
  "accountKey.setNessaHelp": ["AccountKeyChangeResult"],
  "accountKey.listUnlocks": ["AccountKeyListUnlocksResult"],
  "cloud.getUsage": ["CloudUsage"],
}
export const areaMethodChanges = {} as const
