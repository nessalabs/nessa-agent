/* eslint-disable */
/* Generated from protocol/product/v1.json and manifest.json. Do not edit. */
export type AreaShapeName =
  | "ApprovalMode"
  | "ApprovalModeChoice"
  | "ArtifactActor"
  | "ArtifactActorKind"
  | "ArtifactAnchor"
  | "ArtifactComment"
  | "ArtifactCommentCursor"
  | "ArtifactCommentId"
  | "ArtifactCommentReply"
  | "ArtifactFolderId"
  | "ArtifactId"
  | "ArtifactKind"
  | "ArtifactPlace"
  | "ArtifactSource"
  | "ArtifactSourceKind"
  | "ArtifactVersion"
  | "ArtifactsListCommentsResult"
  | "BudgetPeriod"
  | "CloudPageId"
  | "ConnectionChallenge"
  | "ConnectionCloseReason"
  | "ConnectionEnded"
  | "ConnectionReady"
  | "EmptyResult"
  | "FollowId"
  | "FollowPlace"
  | "IssueSourceView"
  | "ListCursor"
  | "McpRemoteErrorDetails"
  | "NativeHooksChoice"
  | "NotAllowedDetails"
  | "OwnerAsk"
  | "OwnerAskAccess"
  | "OwnerAskAssumption"
  | "OwnerAskChoice"
  | "OwnerAskRuleRef"
  | "PageAccess"
  | "PageKind"
  | "ProductGrant"
  | "ProductResource"
  | "RecordScope"
  | "ReferenceKind"
  | "ScreenMark"
  | "ScreenMarkKind"
  | "ScreenSpot"
  | "SessionAgentExit"
  | "SessionArtifact"
  | "SessionMutationResult"
  | "SessionPlanProgress"
  | "SessionQuestionEntry"
  | "SessionSummary"
  | "SessionViewCursor"
  | "WorkOwner"
export const areaShapeSources: Readonly<Record<AreaShapeName, string>> = {
  ApprovalMode: '{"type":["string"],"enum":["ask","auto","full"]}',
  ApprovalModeChoice:
    '{"type":["object"],"additionalProperties":false,"properties":{"id":{"$ref":"ApprovalMode"},"name":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64},"description":{"type":["string"],"minLength":1,"maxLength":512,"x-utf8MaxBytes":512}},"required":["id","name","description"]}',
  ArtifactActor:
    '{"type":["object"],"additionalProperties":false,"properties":{"kind":{"$ref":"ArtifactActorKind"},"person":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"surface":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"personName":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":256},"turnId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"plugin":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64}},"required":["kind","person","surface"]}',
  ArtifactActorKind: '{"type":["string"],"enum":["person","agent"]}',
  ArtifactAnchor:
    '{"type":["object"],"additionalProperties":false,"properties":{"quote":{"type":["string"],"minLength":1,"maxLength":2048,"x-utf8MaxBytes":2048,"pattern":"^[^\\\\u0000]+$"},"prefix":{"type":["string"],"maxLength":32,"pattern":"^[^\\\\u0000]*$"},"suffix":{"type":["string"],"maxLength":32,"pattern":"^[^\\\\u0000]*$"}},"required":["quote","prefix","suffix"]}',
  ArtifactComment:
    '{"type":["object"],"additionalProperties":false,"properties":{"commentId":{"$ref":"ArtifactCommentId"},"artifactId":{"$ref":"ArtifactId"},"version":{"$ref":"ArtifactVersion"},"anchor":{"$ref":"ArtifactAnchor"},"outdated":{"type":["boolean"]},"author":{"$ref":"ArtifactActor"},"text":{"type":["string"],"minLength":1,"maxLength":4096,"x-utf8MaxBytes":4096,"pattern":"^[^\\\\u0000]*[^\\\\s\\\\u0000][^\\\\u0000]*$"},"createdAtMs":{"type":["integer"],"minimum":0},"replies":{"type":["array"],"maxItems":50,"items":{"$ref":"ArtifactCommentReply"}},"replyCount":{"type":["integer"],"minimum":0,"maximum":50},"earlier":{"$ref":"ArtifactCommentCursor"},"resolved":{"type":["boolean"]}},"required":["commentId","artifactId","version","outdated","author","text","createdAtMs","replies","replyCount","resolved"]}',
  ArtifactCommentCursor:
    '{"type":["string"],"minLength":1,"maxLength":20,"pattern":"^[0-9]{1,20}$"}',
  ArtifactCommentId:
    '{"type":["string"],"minLength":32,"maxLength":32,"pattern":"^[0-9a-f]{32}$"}',
  ArtifactCommentReply:
    '{"type":["object"],"additionalProperties":false,"properties":{"replyId":{"$ref":"ArtifactCommentId"},"author":{"$ref":"ArtifactActor"},"text":{"type":["string"],"minLength":1,"maxLength":4096,"x-utf8MaxBytes":4096,"pattern":"^[^\\\\u0000]*[^\\\\s\\\\u0000][^\\\\u0000]*$"},"createdAtMs":{"type":["integer"],"minimum":0}},"required":["replyId","author","text","createdAtMs"]}',
  ArtifactFolderId:
    '{"type":["string"],"minLength":32,"maxLength":32,"pattern":"^[0-9a-f]{32}$"}',
  ArtifactId:
    '{"type":["string"],"minLength":32,"maxLength":32,"pattern":"^[0-9a-f]{32}$"}',
  ArtifactKind:
    '{"type":["string"],"enum":["document","page","dashboard","text","word","spreadsheet","slides","pdf","image","video","audio","code","data","archive","other"]}',
  ArtifactPlace:
    '{"type":["object"],"additionalProperties":false,"properties":{"folderId":{"$ref":"ArtifactFolderId"},"projectId":{"type":["string"],"minLength":13,"maxLength":13,"pattern":"^ch_[a-z2-7]{10}$"}},"required":[]}',
  ArtifactSource:
    '{"type":["object"],"additionalProperties":false,"properties":{"kind":{"$ref":"ArtifactSourceKind"},"lease":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128},"plugin":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64}},"required":["kind"]}',
  ArtifactSourceKind: '{"type":["string"],"enum":["lease","person","plugin"]}',
  ArtifactVersion: '{"type":["integer"],"minimum":1,"maximum":200}',
  ArtifactsListCommentsResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"artifactId":{"$ref":"ArtifactId"},"items":{"type":["array"],"maxItems":32,"items":{"$ref":"ArtifactComment"}},"next":{"$ref":"ArtifactCommentCursor"},"revision":{"type":["integer"],"minimum":1}},"required":["artifactId","items","revision"]}',
  BudgetPeriod: '{"type":["string"],"enum":["day","month"]}',
  CloudPageId:
    '{"type":["string"],"minLength":37,"maxLength":37,"pattern":"^page_[0-9a-f]{32}$"}',
  ConnectionChallenge:
    '{"type":["object"],"additionalProperties":false,"properties":{"minVersion":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"maxVersion":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"nonce":{"type":["string"],"minLength":1,"maxLength":256},"expiresAtSeconds":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["minVersion","maxVersion","nonce","expiresAtSeconds"]}',
  ConnectionCloseReason:
    '{"type":["string"],"enum":["authentication_failed","credential_revoked","credential_expired","authorization_lost","protocol_incompatible","handshake_timeout","temporary_unavailable","gateway_restarting","gateway_overloaded","server_shutdown","transport_interrupted","guest_away","guest_retry","guest_ended"]}',
  ConnectionEnded:
    '{"type":["object"],"additionalProperties":false,"properties":{"code":{"$ref":"ConnectionCloseReason"},"retryable":{"type":["boolean"]},"retryAfterMs":{"type":["integer"],"minimum":0,"maximum":60000}},"required":["code","retryable"]}',
  ConnectionReady:
    '{"type":["object"],"additionalProperties":false,"properties":{"version":{"type":["integer"],"const":1},"gatewayId":{"type":["string"],"minLength":1,"maxLength":256},"buildVersion":{"type":["string"],"minLength":1,"maxLength":64},"principalId":{"type":["string"],"minLength":1,"maxLength":256},"organizationId":{"type":["string"],"minLength":1,"maxLength":256},"membershipId":{"type":["string"],"minLength":1,"maxLength":256},"credentialId":{"type":["string"],"minLength":1,"maxLength":256},"audienceId":{"type":["string"],"minLength":1,"maxLength":256},"expiresAtSeconds":{"type":["integer","null"],"minimum":0,"maximum":9007199254740991},"complete":{"type":["boolean"],"const":true},"grants":{"type":["array"],"items":{"$ref":"ProductGrant"},"maxItems":65536},"methods":{"type":["array"],"items":{"type":["string"]},"maxItems":1024}},"required":["version","gatewayId","buildVersion","principalId","organizationId","membershipId","credentialId","audienceId","expiresAtSeconds","complete","grants","methods"]}',
  EmptyResult:
    '{"type":["object"],"additionalProperties":false,"properties":{},"required":[]}',
  FollowId: '{"type":["string"],"minLength":1,"maxLength":64}',
  FollowPlace: '{"type":["string"],"maxLength":1024}',
  IssueSourceView:
    '{"type":["object"],"additionalProperties":false,"required":["kind","state"],"properties":{"kind":{"type":["string"],"enum":["nessa","github","provider"]},"repository":{"type":["string"],"minLength":3,"maxLength":140,"pattern":"^[A-Za-z0-9][A-Za-z0-9-]{0,38}/[A-Za-z0-9._-]{1,100}$"},"repositoryId":{"type":["integer"],"minimum":1,"maximum":9007199254740991},"state":{"type":["string"],"enum":["pending","armed"]}}}',
  ListCursor:
    '{"type":["string"],"minLength":1,"maxLength":512,"pattern":"^[A-Za-z0-9_-]+$"}',
  McpRemoteErrorDetails:
    '{"type":["object"],"additionalProperties":false,"properties":{"code":{"type":["integer"],"minimum":-9007199254740991,"maximum":9007199254740991},"message":{"type":["string"],"maxLength":512,"x-utf8MaxBytes":2048}},"required":["code","message"]}',
  NativeHooksChoice: '{"type":["string"],"enum":["off","on"]}',
  NotAllowedDetails:
    '{"type":["object"],"additionalProperties":false,"required":[],"properties":{"missing":{"type":["string"],"minLength":1,"maxLength":64},"closed":{"type":["boolean"],"const":true}}}',
  OwnerAsk:
    '{"type":["object"],"additionalProperties":false,"properties":{"askId":{"type":["string"],"minLength":32,"maxLength":32,"pattern":"^[0-9a-f]{32}$"},"question":{"type":["string"],"minLength":1,"maxLength":160,"x-utf8MaxBytes":160},"choices":{"type":["array"],"minItems":2,"maxItems":4,"items":{"$ref":"OwnerAskChoice"}},"recommended":{"type":["integer"],"minimum":0,"maximum":3},"reason":{"type":["string"],"minLength":1,"maxLength":200,"x-utf8MaxBytes":200},"askedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"shownAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"callPauseEndedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"access":{"$ref":"OwnerAskAccess"},"summary":{"type":["string"],"minLength":1,"maxLength":200,"x-utf8MaxBytes":200},"autoPick":{"type":["string"],"enum":["allowed","never"]},"background":{"type":["string"],"minLength":1,"maxLength":3000,"x-utf8MaxBytes":3000},"steps":{"type":["array"],"maxItems":6,"items":{"type":["string"],"minLength":1,"maxLength":120,"x-utf8MaxBytes":120}},"assumptions":{"type":["array"],"maxItems":4,"items":{"$ref":"OwnerAskAssumption"}},"askedOf":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"kind":{"type":["string"],"enum":["rule"]},"screeningDeadlineMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"stakes":{"type":["string"],"enum":["low","medium","high"]},"whyYou":{"type":["string"],"minLength":1,"maxLength":160,"x-utf8MaxBytes":160}},"required":["askId","question","choices","recommended","reason","askedAtMs"]}',
  OwnerAskAccess:
    '{"type":["object"],"additionalProperties":false,"properties":{"mode":{"type":["string"],"enum":["auto","full"]},"grants":{"type":["array"],"minItems":3,"maxItems":3,"items":{"type":["string"],"minLength":1,"maxLength":200,"x-utf8MaxBytes":200}}},"required":["mode","grants"]}',
  OwnerAskAssumption:
    '{"type":["object"],"additionalProperties":false,"properties":{"text":{"type":["string"],"minLength":1,"maxLength":200,"x-utf8MaxBytes":200},"basis":{"type":["string"],"enum":["guess","fact","rule"]},"rule":{"$ref":"OwnerAskRuleRef"}},"required":["text","basis"]}',
  OwnerAskChoice:
    '{"type":["object"],"additionalProperties":false,"properties":{"label":{"type":["string"],"minLength":1,"maxLength":40,"x-utf8MaxBytes":40},"consequence":{"type":["string"],"minLength":1,"maxLength":200,"x-utf8MaxBytes":200},"undo":{"type":["string"],"enum":["easy","costly","no"]},"effort":{"type":["string"],"enum":["small","medium","large"]},"pros":{"type":["array"],"maxItems":2,"items":{"type":["string"],"minLength":1,"maxLength":120,"x-utf8MaxBytes":120}},"cons":{"type":["array"],"maxItems":2,"items":{"type":["string"],"minLength":1,"maxLength":120,"x-utf8MaxBytes":120}},"detail":{"type":["string"],"minLength":1,"maxLength":2000,"x-utf8MaxBytes":2000},"picks":{"type":["string"],"enum":["folder"]}},"required":["label","consequence"]}',
  OwnerAskRuleRef:
    '{"type":["object"],"additionalProperties":false,"properties":{"id":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64},"revision":{"type":["integer"],"minimum":1,"maximum":9007199254740991}},"required":["id","revision"]}',
  PageAccess: '{"type":["string"],"enum":["public","link","private"]}',
  PageKind: '{"type":["string"],"enum":["app","doc"]}',
  ProductGrant:
    '{"type":["object"],"additionalProperties":false,"properties":{"action":{"type":["string"],"minLength":1,"maxLength":256},"resource":{"$ref":"ProductResource"}},"required":["action","resource"]}',
  ProductResource:
    '{"type":["object"],"additionalProperties":false,"properties":{"organizationId":{"type":["string"],"minLength":1,"maxLength":256},"id":{"type":["string"],"minLength":1,"maxLength":256}},"required":["organizationId","id"]}',
  RecordScope:
    '{"type":["object"],"additionalProperties":false,"properties":{"receiver":{"type":["string"],"x-utf8MaxBytes":128},"origin":{"type":["string"],"x-utf8MaxBytes":128},"stream":{"type":["string"],"x-utf8MaxBytes":128},"incarnation":{"type":["string"],"x-utf8MaxBytes":128},"schema":{"type":["string"],"x-utf8MaxBytes":128},"accessEpoch":{"type":["string"],"x-utf8MaxBytes":128}},"required":["receiver","origin","stream","incarnation","schema","accessEpoch"]}',
  ReferenceKind: '{"type":["string"],"enum":["session"]}',
  ScreenMark:
    '{"type":["object"],"additionalProperties":false,"properties":{"kind":{"$ref":"ScreenMarkKind"},"from":{"$ref":"ScreenSpot"},"to":{"$ref":"ScreenSpot"},"label":{"type":["string"],"minLength":1,"maxLength":24}},"required":["kind","from","to"]}',
  ScreenMarkKind:
    '{"type":["string"],"enum":["circle","box","underline","arrow","bracket"]}',
  ScreenSpot:
    '{"type":["object"],"additionalProperties":false,"properties":{"x":{"type":["integer"],"minimum":0,"maximum":1000},"y":{"type":["integer"],"minimum":0,"maximum":1000}},"required":["x","y"]}',
  SessionAgentExit:
    '{"type":["object"],"additionalProperties":false,"properties":{"code":{"type":["integer"],"minimum":-2147483648,"maximum":2147483647},"signal":{"type":["integer"],"minimum":1,"maximum":2147483647}},"required":[]}',
  SessionArtifact:
    '{"type":["object"],"additionalProperties":false,"properties":{"artifactId":{"$ref":"ArtifactId"},"version":{"$ref":"ArtifactVersion"},"source":{"$ref":"ArtifactSource"},"actor":{"$ref":"ArtifactActor"},"recordedAtMs":{"type":["integer"],"minimum":0},"turnId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"name":{"type":["string"],"minLength":1,"maxLength":255,"x-utf8MaxBytes":255},"title":{"type":["string"],"minLength":1,"maxLength":255,"x-utf8MaxBytes":255},"digest":{"type":["string"],"minLength":71,"maxLength":71,"pattern":"^sha256:[0-9a-f]{64}$"},"mediaType":{"type":["string"],"minLength":3,"maxLength":127,"x-utf8MaxBytes":127},"size":{"type":["integer"],"minimum":1,"maximum":67108864},"commentId":{"$ref":"ArtifactCommentId"}},"required":["artifactId","version","source","actor","recordedAtMs","name","digest","mediaType","size"]}',
  SessionMutationResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"applied":{"type":["boolean"]}},"required":["requestId","applied"]}',
  SessionPlanProgress:
    '{"type":["object"],"additionalProperties":false,"properties":{"completed":{"type":["integer"],"minimum":0,"maximum":256},"inProgress":{"type":["integer"],"minimum":0,"maximum":256},"total":{"type":["integer"],"minimum":1,"maximum":256}},"required":["completed","inProgress","total"]}',
  SessionQuestionEntry:
    '{"type":["object"],"additionalProperties":false,"properties":{"questionSetId":{"type":["string"],"minLength":32,"maxLength":32,"pattern":"^[0-9a-f]{32}$"},"message":{"type":["string"],"minLength":1,"maxLength":48,"x-utf8MaxBytes":48}},"required":["questionSetId","message"]}',
  SessionSummary:
    '{"type":["object"],"additionalProperties":false,"properties":{"sessionId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"title":{"type":["string","null"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"preview":{"type":["string","null"],"minLength":1,"maxLength":512,"x-utf8MaxBytes":512},"createdAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"updatedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"running":{"type":["boolean"]},"runningSinceMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"plan":{"$ref":"SessionPlanProgress"},"archived":{"type":["boolean"]},"projectId":{"type":["string"],"minLength":13,"maxLength":13,"pattern":"^ch_[a-z2-7]{10}$"},"ask":{"$ref":"OwnerAsk"},"questions":{"type":["array"],"maxItems":16,"items":{"$ref":"SessionQuestionEntry"}}},"required":["sessionId","title","preview","createdAtMs","updatedAtMs","running","archived"]}',
  SessionViewCursor:
    '{"type":["object"],"additionalProperties":false,"properties":{"incarnation":{"type":["string"],"minLength":1,"maxLength":128},"position":{"type":["string"],"pattern":"^(0|[1-9][0-9]{0,19})$","maxLength":20}},"required":["incarnation","position"]}',
  WorkOwner:
    '{"type":["object"],"additionalProperties":false,"required":["kind","id"],"properties":{"kind":{"type":["string"],"enum":["person","group"]},"id":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256}}}',
}
export const areaEventPayloads: Readonly<Record<string, readonly string[] | null>> = {
  "connection.challenged": ["ConnectionChallenge"],
  "connection.ended": ["ConnectionEnded"],
}
export const areaEventNames = {
  ConnectionChallenged: "connection.challenged",
  ConnectionEnded: "connection.ended",
} as const
