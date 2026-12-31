/* eslint-disable */
/* Generated from protocol/product/v1.json and manifest.json. Do not edit. */
export type AreaShapeName =
  | "AgentProfile"
  | "AgentProfilesListResult"
  | "ConnectorChangeResult"
  | "ConnectorKind"
  | "ConnectorStatus"
  | "ConnectorsAuthorizeResult"
  | "ConnectorsListResult"
  | "CredentialsCreateLoginCodeResult"
  | "CredentialsIssueResult"
  | "CredentialsListResult"
  | "CredentialsRevokeResult"
  | "DirectoryCapability"
  | "DirectoryGrant"
  | "DirectoryOrganization"
  | "DirectoryPerson"
  | "DirectoryTeam"
  | "EnterpriseAdminRow"
  | "EnterpriseCreateInviteResult"
  | "EnterpriseGetInviteResult"
  | "EnterpriseGetResult"
  | "EnterpriseGetWaitingInviteResult"
  | "EnterpriseInviteIssuer"
  | "EnterpriseJoinResult"
  | "EnterpriseLeaveResult"
  | "EnterpriseListAdminsResult"
  | "EnterpriseListInvitesResult"
  | "EnterpriseListPeopleResult"
  | "EnterpriseListTeamsResult"
  | "EnterpriseOpenInvite"
  | "EnterpriseOrganization"
  | "EnterprisePeopleOrg"
  | "EnterprisePeoplePerson"
  | "EnterprisePrepareChangeResult"
  | "EnterpriseRevisionResult"
  | "EnterpriseRole"
  | "EnterpriseSearchPeopleResult"
  | "EnterpriseViewAge"
  | "FolderGrantsListResult"
  | "FolderGrantsRevokeResult"
  | "FolderGrantsSetResult"
  | "GithubAppGetResult"
  | "GithubAppRegisterResult"
  | "GrantFollowed"
  | "GrantHeld"
  | "GrantsListResult"
  | "GrantsSetResult"
  | "GroupChangeResult"
  | "GroupMemberView"
  | "GroupView"
  | "GroupsListMembersResult"
  | "GroupsListResult"
  | "GuestsDialResult"
  | "GuestsGetKeyResult"
  | "GuestsRefreshResult"
  | "InvitesCreateResult"
  | "InvitesListResult"
  | "IssuedCredentialResult"
  | "LinkedFolder"
  | "LinkedFolderList"
  | "MembershipRole"
  | "MembershipSource"
  | "OfferSubject"
  | "OrganizationDirectoryListing"
  | "OrganizationGetMembershipSourceResult"
  | "OrganizationGetPolicyResult"
  | "OrganizationLinkStatusResult"
  | "OrganizationLinkView"
  | "OrganizationListKeysResult"
  | "OrganizationProveGatewayResult"
  | "OrganizationRule"
  | "OrganizationSetPolicyResult"
  | "OrganizationStatementResult"
  | "OrganizationUnlinkResult"
  | "OwnerChoice"
  | "OwnerPerson"
  | "OwnersListPeopleResult"
  | "OwnersListResult"
  | "OwnersSetResult"
  | "PeopleRenameResult"
  | "PersonChangeResult"
  | "PersonInvite"
  | "PersonName"
  | "ProductCredentialMetadata"
  | "ProfileChangeResult"
  | "SessionCapability"
  | "SessionShare"
  | "SessionSharesCursor"
  | "SessionToolPolicy"
  | "SessionToolPreset"
  | "ShareAccessLevel"
  | "ShareCandidateOrganization"
  | "ShareCandidateOutsideTeam"
  | "ShareCandidatePerson"
  | "ShareCandidateTeam"
  | "ShareChangeResult"
  | "ShareOfferView"
  | "ShareOffersCreateResult"
  | "ShareOffersListResult"
  | "ShareReceivedCursor"
  | "ShareSubjectRef"
  | "ShareView"
  | "SharedResourceRef"
  | "SharesGetCandidatesResult"
  | "SharesListReceivedResult"
  | "SharesListResult"
  | "SharesListSessionsResult"
  | "TeamConnector"
  | "TeamProfileModel"
  | "VisitorOffer"
  | "VisitorsAttestResult"
  | "VisitorsListOffersResult"
export const areaShapeSources: Readonly<Record<AreaShapeName, string>> = {
  AgentProfile:
    '{"type":["object"],"additionalProperties":false,"properties":{"profileId":{"type":["string"],"pattern":"^pf_[a-z2-7]{10}$","minLength":13,"maxLength":13},"ownerId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"name":{"type":["string"],"minLength":1,"maxLength":80},"agent":{"type":["string"],"enum":["claude","codex"]},"model":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"approvalMode":{"$ref":"ApprovalMode"},"connectorIds":{"type":["array"],"maxItems":32,"uniqueItems":true,"items":{"type":["string"],"pattern":"^cn_[a-z2-7]{10}$","minLength":13,"maxLength":13}},"boundSessions":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["profileId","ownerId","name","agent","model","approvalMode","connectorIds","boundSessions"]}',
  AgentProfilesListResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"revision":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"items":{"type":["array"],"maxItems":256,"items":{"$ref":"AgentProfile"}},"sessionProfileId":{"type":["string"],"pattern":"^pf_[a-z2-7]{10}$","minLength":13,"maxLength":13},"models":{"type":["array"],"maxItems":512,"items":{"$ref":"TeamProfileModel"}}},"required":["revision","items"]}',
  ConnectorChangeResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"applied":{"type":["boolean"]},"revision":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"connectorId":{"type":["string"],"pattern":"^cn_[a-z2-7]{10}$","minLength":13,"maxLength":13}},"required":["requestId","applied","revision","connectorId"]}',
  ConnectorKind: '{"type":["string"],"enum":["remote_mcp","github_app"]}',
  ConnectorStatus:
    '{"type":["string"],"enum":["ready","needs_consent","consent_pending","not_required","unavailable"]}',
  ConnectorsAuthorizeResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"status":{"type":["string"],"enum":["not_required","pending_consent","ready"]},"attemptId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"consentUrl":{"type":["string"],"maxLength":4096},"deadlineMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"generation":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["status"]}',
  ConnectorsListResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"revision":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"items":{"type":["array"],"maxItems":256,"items":{"$ref":"TeamConnector"}}},"required":["revision","items"]}',
  CredentialsCreateLoginCodeResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"code":{"type":["string"],"pattern":"^[0-9a-f]{64}$"},"credentialId":{"type":["string"],"minLength":1,"maxLength":256},"expiresAtSeconds":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["code","credentialId","expiresAtSeconds"]}',
  CredentialsIssueResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"credential":{"$ref":"ProductCredentialMetadata"},"secretUnavailable":{"type":["boolean"],"const":true}},"required":["credential","secretUnavailable"]}',
  CredentialsListResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"items":{"type":["array"],"items":{"$ref":"ProductCredentialMetadata"},"maxItems":1000},"outdated":{"type":["array"],"items":{"type":["string"],"minLength":1,"maxLength":256},"maxItems":1000},"next":{"type":["string"],"minLength":1,"maxLength":256}},"required":["items"]}',
  CredentialsRevokeResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"credentialId":{"type":["string"],"minLength":1,"maxLength":256},"revision":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["credentialId","revision"]}',
  DirectoryCapability: '{"type":["string"],"enum":["read","write"]}',
  DirectoryGrant:
    '{"type":["object"],"additionalProperties":false,"properties":{"receiverId":{"type":["string"],"minLength":1,"maxLength":256},"revision":{"type":["integer"],"minimum":1,"maximum":9007199254740991},"path":{"type":["string"],"minLength":1,"maxLength":4096},"capabilities":{"type":["array"],"maxItems":2,"items":{"$ref":"DirectoryCapability"}}},"required":["receiverId","revision","capabilities"]}',
  DirectoryOrganization:
    '{"type":["object"],"additionalProperties":false,"required":["organization","name"],"properties":{"organization":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"name":{"type":["string"],"minLength":1,"maxLength":64}}}',
  DirectoryPerson:
    '{"type":["object"],"additionalProperties":false,"required":["person","name","email","standing","organizations"],"properties":{"person":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128},"name":{"type":["string"],"minLength":1,"maxLength":64},"email":{"type":["string","null"],"minLength":1,"maxLength":254},"standing":{"type":["string"],"enum":["active","suspended"]},"organizations":{"type":["array"],"maxItems":32,"items":{"$ref":"DirectoryOrganization"}}}}',
  DirectoryTeam:
    '{"type":["object"],"additionalProperties":false,"required":["group","name","members"],"properties":{"group":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"name":{"type":["string"],"minLength":1,"maxLength":80},"members":{"type":["array","null"],"items":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128}}}}',
  EnterpriseAdminRow:
    '{"type":["object"],"additionalProperties":false,"required":["person","name","organization"],"properties":{"person":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128},"name":{"type":["string","null"],"minLength":1,"maxLength":64},"organization":{"anyOf":[{"$ref":"DirectoryOrganization"},{"type":["null"]}]}}}',
  EnterpriseCreateInviteResult:
    '{"type":["object"],"additionalProperties":false,"required":["revision","invite","token","fingerprint","expiresAtMs"],"properties":{"revision":{"type":["integer"],"minimum":1,"maximum":9007199254740991},"invite":{"type":["string"],"minLength":26,"maxLength":26},"token":{"type":["string"],"minLength":1,"maxLength":4096,"x-utf8MaxBytes":4096},"fingerprint":{"type":["string"],"minLength":19,"maxLength":19},"expiresAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991}}}',
  EnterpriseGetInviteResult:
    '{"type":["object"],"additionalProperties":false,"required":["enterprise","enterpriseName","organizationName","expiresAtMs","authorityOrigin","fingerprint"],"properties":{"enterprise":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128},"enterpriseName":{"type":["string"],"minLength":1,"maxLength":64},"organizationName":{"type":["string"],"minLength":1,"maxLength":64},"expiresAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"authorityOrigin":{"type":["string"],"minLength":1,"maxLength":2048,"x-utf8MaxBytes":2048},"fingerprint":{"type":["string"],"minLength":19,"maxLength":19}}}',
  EnterpriseGetResult:
    '{"type":["object"],"additionalProperties":false,"required":["enterpriseId","name","ofOne","role","organizations","complete","view"],"properties":{"enterpriseId":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128},"name":{"type":["string"],"minLength":1,"maxLength":64},"ofOne":{"type":["boolean"]},"role":{"anyOf":[{"$ref":"EnterpriseRole"},{"type":["null"]}]},"organizations":{"type":["array"],"maxItems":1000,"items":{"$ref":"EnterpriseOrganization"}},"complete":{"type":["boolean"]},"view":{"$ref":"EnterpriseViewAge"}}}',
  EnterpriseGetWaitingInviteResult:
    '{"type":["object"],"additionalProperties":false,"required":["token"],"properties":{"token":{"type":["string","null"],"minLength":1,"maxLength":4096,"x-utf8MaxBytes":4096}}}',
  EnterpriseInviteIssuer:
    '{"type":["object"],"additionalProperties":false,"required":["person","name"],"properties":{"person":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128},"name":{"type":["string"],"minLength":1,"maxLength":128}}}',
  EnterpriseJoinResult:
    '{"type":["object"],"additionalProperties":false,"required":["state","enterprise","revision"],"properties":{"state":{"type":["string"],"enum":["joined"]},"enterprise":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128},"revision":{"type":["integer"],"minimum":1,"maximum":9007199254740991}}}',
  EnterpriseLeaveResult:
    '{"type":["object"],"additionalProperties":false,"required":["state"],"properties":{"state":{"type":["string"],"enum":["leaving"]}}}',
  EnterpriseListAdminsResult:
    '{"type":["object"],"additionalProperties":false,"required":["items","complete"],"properties":{"items":{"type":["array"],"maxItems":64,"items":{"$ref":"EnterpriseAdminRow"}},"complete":{"type":["boolean"]}}}',
  EnterpriseListInvitesResult:
    '{"type":["object"],"additionalProperties":false,"required":["items","complete"],"properties":{"items":{"type":["array"],"maxItems":256,"items":{"$ref":"EnterpriseOpenInvite"}},"complete":{"type":["boolean"]}}}',
  EnterpriseListPeopleResult:
    '{"type":["object"],"additionalProperties":false,"required":["items","next"],"properties":{"items":{"type":["array"],"maxItems":32,"items":{"$ref":"EnterprisePeoplePerson"}},"next":{"type":["string","null"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128}}}',
  EnterpriseListTeamsResult:
    '{"type":["object"],"additionalProperties":false,"required":["items","complete"],"properties":{"items":{"type":["array"],"maxItems":1000,"items":{"$ref":"DirectoryTeam"}},"complete":{"type":["boolean"]}}}',
  EnterpriseOpenInvite:
    '{"type":["object"],"additionalProperties":false,"required":["invite","organizationName","issuedBy","expiresAtMs"],"properties":{"invite":{"type":["string"],"minLength":26,"maxLength":26},"organizationName":{"type":["string"],"minLength":1,"maxLength":64},"issuedBy":{"anyOf":[{"$ref":"EnterpriseInviteIssuer"},{"type":["null"]}]},"expiresAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991}}}',
  EnterpriseOrganization:
    '{"type":["object"],"additionalProperties":false,"required":["organizationId","name","state","yours"],"properties":{"organizationId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"name":{"type":["string"],"minLength":1,"maxLength":64},"state":{"type":["string"],"enum":["joined","leaving","left"]},"yours":{"type":["boolean"]}}}',
  EnterprisePeopleOrg:
    '{"type":["object"],"additionalProperties":false,"required":["organization","name"],"properties":{"organization":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"name":{"type":["string"],"minLength":1,"maxLength":64}}}',
  EnterprisePeoplePerson:
    '{"type":["object"],"additionalProperties":false,"required":["person","name","email","standing","organizations"],"properties":{"person":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128},"name":{"type":["string"],"minLength":1,"maxLength":64},"email":{"type":["string","null"],"minLength":1,"maxLength":254,"x-utf8MaxBytes":254},"standing":{"type":["string"],"enum":["active","suspended","removed"]},"organizations":{"type":["array"],"items":{"$ref":"EnterprisePeopleOrg"}}}}',
  EnterprisePrepareChangeResult:
    '{"type":["object"],"additionalProperties":false,"required":["revision","nonce","issuer","clientId"],"properties":{"revision":{"type":["integer"],"minimum":1,"maximum":9007199254740991},"nonce":{"type":["string","null"],"minLength":43,"maxLength":43},"issuer":{"type":["string"],"minLength":1,"maxLength":255,"x-utf8MaxBytes":255},"clientId":{"type":["string"],"minLength":1,"maxLength":255,"x-utf8MaxBytes":255}}}',
  EnterpriseRevisionResult:
    '{"type":["object"],"additionalProperties":false,"required":["revision"],"properties":{"revision":{"type":["integer"],"minimum":1,"maximum":9007199254740991}}}',
  EnterpriseRole: '{"type":["string"],"enum":["admin","member"]}',
  EnterpriseSearchPeopleResult:
    '{"type":["object"],"additionalProperties":false,"required":["items","next"],"properties":{"items":{"type":["array"],"maxItems":32,"items":{"$ref":"DirectoryPerson"}},"next":{"type":["string","null"],"minLength":1,"maxLength":1024,"x-utf8MaxBytes":1024}}}',
  EnterpriseViewAge:
    '{"type":["object"],"additionalProperties":false,"required":["revision","issuedAtMs","ageMs","maxAgeMs","fresh"],"properties":{"revision":{"type":["integer"],"minimum":1,"maximum":9007199254740991},"issuedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"ageMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"maxAgeMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"fresh":{"type":["boolean"]}}}',
  FolderGrantsListResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"items":{"type":["array"],"maxItems":1000,"items":{"$ref":"DirectoryGrant"}},"next":{"type":["string"],"minLength":1,"maxLength":258}},"required":["items"]}',
  FolderGrantsRevokeResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"revision":{"type":["integer"],"minimum":1,"maximum":9007199254740991}},"required":[]}',
  FolderGrantsSetResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"revision":{"type":["integer"],"minimum":1,"maximum":9007199254740991}},"required":["revision"]}',
  GithubAppGetResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"registered":{"type":["boolean"]},"githubAppId":{"type":["integer"],"minimum":1,"maximum":9007199254740991},"slug":{"type":["string"],"minLength":1,"maxLength":100},"owner":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"installUrl":{"type":["string"],"maxLength":4096}},"required":["registered"]}',
  GithubAppRegisterResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"status":{"type":["string"],"enum":["pending","registered"]},"startUrl":{"type":["string"],"maxLength":4096},"deadlineMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["status"]}',
  GrantFollowed:
    '{"type":["object"],"additionalProperties":false,"required":["sessionId"],"properties":{"sessionId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"grant":{"$ref":"GrantHeld"}}}',
  GrantHeld:
    '{"type":["object"],"additionalProperties":false,"required":["capabilities","revision"],"properties":{"capabilities":{"type":["string"],"enum":["read","read+comment","read+comment+drive"]},"revision":{"type":["string"],"pattern":"^(0|[1-9][0-9]{0,19})$","maxLength":20}}}',
  GrantsListResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"items":{"type":["array"],"items":{"$ref":"SessionShare"},"maxItems":8},"changeRevision":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"next":{"$ref":"SessionSharesCursor"}},"required":["items","changeRevision"]}',
  GrantsSetResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"applied":{"type":["boolean"]},"revision":{"type":["integer"],"minimum":1,"maximum":9007199254740991}},"required":["requestId","applied","revision"]}',
  GroupChangeResult:
    '{"type":["object"],"additionalProperties":false,"required":["revision","groupId"],"properties":{"revision":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"groupId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256}}}',
  GroupMemberView:
    '{"type":["object"],"additionalProperties":false,"required":["membershipId","principalId","role"],"properties":{"membershipId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"principalId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"role":{"$ref":"MembershipRole"},"displayName":{"$ref":"PersonName"}}}',
  GroupView:
    '{"type":["object"],"additionalProperties":false,"required":["groupId","parentId","name","memberCount"],"properties":{"groupId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"parentId":{"type":["string","null"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"name":{"type":["string"],"minLength":1,"maxLength":80},"memberCount":{"type":["integer"],"minimum":0,"maximum":32}}}',
  GroupsListMembersResult:
    '{"type":["object"],"additionalProperties":false,"required":["revision","groupId","items"],"properties":{"revision":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"groupId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"items":{"type":["array"],"maxItems":32,"items":{"$ref":"GroupMemberView"}}}}',
  GroupsListResult:
    '{"type":["object"],"additionalProperties":false,"required":["revision","items"],"properties":{"revision":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"items":{"type":["array"],"maxItems":64,"items":{"$ref":"GroupView"}}}}',
  GuestsDialResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"path":{"type":["string"],"pattern":"^/guest/[0-9a-f]{64}/connection$"}},"required":["path"]}',
  GuestsGetKeyResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"guestKey":{"type":["string"],"pattern":"^[0-9a-f]{64}$"}},"required":["guestKey"]}',
  GuestsRefreshResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"untilMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["untilMs"]}',
  InvitesCreateResult:
    '{"type":["object"],"additionalProperties":false,"required":["inviteId"],"properties":{"inviteId":{"type":["string"],"minLength":5,"maxLength":132,"pattern":"^(inv_[0-9]+|sub_[A-Za-z0-9_.:-]+)$"}}}',
  InvitesListResult:
    '{"type":["object"],"additionalProperties":false,"required":["items"],"properties":{"items":{"type":["array"],"maxItems":32,"items":{"$ref":"PersonInvite"}},"next":{"type":["string"],"minLength":5,"maxLength":132,"pattern":"^(inv_[0-9]+|sub_[A-Za-z0-9_.:-]+)$"}}}',
  IssuedCredentialResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"credential":{"$ref":"ProductCredentialMetadata"},"secret":{"type":["string"],"minLength":1,"maxLength":16384}},"required":["credential","secret"]}',
  LinkedFolder:
    '{"type":["object"],"additionalProperties":false,"properties":{"path":{"type":["string"],"minLength":1,"maxLength":4096,"x-utf8MaxBytes":4096}},"required":["path"]}',
  LinkedFolderList:
    '{"type":["object"],"additionalProperties":false,"properties":{"items":{"type":["array"],"maxItems":49152,"items":{"$ref":"LinkedFolder"}}},"required":["items"]}',
  MembershipRole: '{"type":["string"],"enum":["admin","member"]}',
  MembershipSource: '{"type":["string"],"enum":["feed","listing","roster","token"]}',
  OfferSubject:
    '{"type":["object"],"additionalProperties":false,"properties":{"kind":{"type":["string"],"enum":["person","group"]},"id":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256}},"required":["kind","id"]}',
  OrganizationDirectoryListing: '{"type":["string"],"enum":["listed","hidden"]}',
  OrganizationGetMembershipSourceResult:
    '{"type":["object"],"additionalProperties":false,"required":["managed"],"properties":{"source":{"$ref":"MembershipSource"},"managed":{"type":["boolean"]}}}',
  OrganizationGetPolicyResult:
    '{"type":["object"],"additionalProperties":false,"required":["revision","rule","chosen"],"properties":{"revision":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"rule":{"$ref":"OrganizationRule"},"chosen":{"type":["boolean"]}}}',
  OrganizationLinkStatusResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"link":{"$ref":"OrganizationLinkView"},"gatewayKey":{"type":["string"],"pattern":"^[0-9a-f]{64}$","minLength":64,"maxLength":64,"x-utf8MaxBytes":64},"sharedWith":{"type":["array"],"maxItems":128,"items":{"$ref":"OfferSubject"}},"sharedWithComplete":{"type":["boolean"]}},"required":[]}',
  OrganizationLinkView:
    '{"type":["object"],"additionalProperties":false,"properties":{"organizationId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"organizationName":{"type":["string"],"minLength":1,"maxLength":120,"x-utf8MaxBytes":480},"keys":{"type":["array"],"minItems":1,"maxItems":4,"items":{"type":["string"],"pattern":"^[0-9a-f]{64}$","minLength":64,"maxLength":64,"x-utf8MaxBytes":64}},"registeredUntilMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"renewFromMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"relay":{"type":["string"],"minLength":1,"maxLength":512,"x-utf8MaxBytes":512}},"required":["organizationId","organizationName","keys","registeredUntilMs","renewFromMs"]}',
  OrganizationListKeysResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"organizationId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"organizationName":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"items":{"type":["array"],"minItems":1,"maxItems":4,"items":{"type":["string"],"pattern":"^[0-9a-f]{64}$","minLength":64,"maxLength":64,"x-utf8MaxBytes":64}},"relay":{"type":["string"],"minLength":1,"maxLength":255,"x-utf8MaxBytes":255}},"required":["organizationId","organizationName","items"]}',
  OrganizationProveGatewayResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"gatewayKey":{"type":["string"],"pattern":"^[0-9a-f]{64}$","minLength":64,"maxLength":64,"x-utf8MaxBytes":64},"proof":{"type":["string"],"pattern":"^[0-9a-f]{128}$","minLength":128,"maxLength":128,"x-utf8MaxBytes":128},"provedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["gatewayKey","proof","provedAtMs"]}',
  OrganizationRule:
    '{"type":["object"],"additionalProperties":false,"required":["directory","sharingOut","sharingIn"],"properties":{"directory":{"$ref":"OrganizationDirectoryListing"},"sharingOut":{"type":["boolean"]},"sharingIn":{"type":["boolean"]}}}',
  OrganizationSetPolicyResult:
    '{"type":["object"],"additionalProperties":false,"required":["revision"],"properties":{"revision":{"type":["integer"],"minimum":0,"maximum":9007199254740991}}}',
  OrganizationStatementResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"statement":{"type":["string"],"minLength":1,"maxLength":16384,"x-utf8MaxBytes":16384},"untilMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"serverNowMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["statement","untilMs","serverNowMs"]}',
  OrganizationUnlinkResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"removedShares":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["removedShares"]}',
  OwnerChoice:
    '{"type":["object"],"additionalProperties":false,"required":["owner","name","people"],"properties":{"owner":{"$ref":"WorkOwner"},"name":{"type":["string","null"],"minLength":1,"maxLength":80},"people":{"type":["integer"],"minimum":1,"maximum":9007199254740991}}}',
  OwnerPerson:
    '{"type":["object"],"additionalProperties":false,"required":["principalId","you"],"properties":{"principalId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"you":{"type":["boolean"]},"displayName":{"$ref":"PersonName"}}}',
  OwnersListPeopleResult:
    '{"type":["object"],"additionalProperties":false,"required":["items","complete"],"properties":{"items":{"type":["array"],"maxItems":128,"items":{"$ref":"OwnerPerson"}},"complete":{"type":["boolean"]}}}',
  OwnersListResult:
    '{"type":["object"],"additionalProperties":false,"required":["revision","items"],"properties":{"revision":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"items":{"type":["array"],"minItems":1,"maxItems":65,"items":{"$ref":"OwnerChoice"}}}}',
  OwnersSetResult:
    '{"type":["object"],"additionalProperties":false,"required":["from","to","sessions"],"properties":{"from":{"$ref":"WorkOwner"},"to":{"$ref":"WorkOwner"},"sessions":{"type":["integer"],"minimum":0,"maximum":9007199254740991}}}',
  PeopleRenameResult:
    '{"type":["object"],"additionalProperties":false,"required":["revision"],"properties":{"revision":{"type":["integer"],"minimum":0,"maximum":9007199254740991}}}',
  PersonChangeResult:
    '{"type":["object"],"additionalProperties":false,"properties":{},"required":[]}',
  PersonInvite:
    '{"type":["object"],"additionalProperties":false,"required":["inviteId","email","role","invitedAtSeconds"],"properties":{"inviteId":{"type":["string"],"minLength":5,"maxLength":132,"pattern":"^(inv_[0-9]+|sub_[A-Za-z0-9_.:-]+)$"},"email":{"type":["string"],"minLength":3,"maxLength":254,"x-utf8MaxBytes":254},"role":{"$ref":"MembershipRole"},"displayName":{"$ref":"PersonName"},"invitedBy":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"invitedAtSeconds":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"expiresAtSeconds":{"type":["integer"],"minimum":0,"maximum":9007199254740991}}}',
  PersonName: '{"type":["string"],"minLength":1,"maxLength":64}',
  ProductCredentialMetadata:
    '{"type":["object"],"additionalProperties":false,"properties":{"id":{"type":["string"],"minLength":1,"maxLength":256},"principalId":{"type":["string"],"minLength":1,"maxLength":256},"organizationId":{"type":["string"],"minLength":1,"maxLength":256},"audienceId":{"type":["string"],"minLength":1,"maxLength":256},"issuedAtSeconds":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"expiresAtSeconds":{"type":["integer","null"],"minimum":0,"maximum":9007199254740991},"revokedAtSeconds":{"type":["integer","null"],"minimum":0},"grants":{"type":["array"],"items":{"$ref":"ProductGrant"}}},"required":["id","principalId","organizationId","audienceId","issuedAtSeconds","expiresAtSeconds","revokedAtSeconds","grants"]}',
  ProfileChangeResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"applied":{"type":["boolean"]},"revision":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"profileId":{"type":["string"],"pattern":"^pf_[a-z2-7]{10}$","minLength":13,"maxLength":13}},"required":["requestId","applied","revision","profileId"]}',
  SessionCapability: '{"type":["string"],"enum":["read","comment","drive"]}',
  SessionShare:
    '{"type":["object"],"additionalProperties":false,"properties":{"credentialId":{"type":["string"],"minLength":1,"maxLength":256},"capabilities":{"type":["array"],"minItems":1,"maxItems":3,"uniqueItems":true,"items":{"$ref":"SessionCapability"}},"policy":{"$ref":"SessionToolPolicy"},"revision":{"type":["integer"],"minimum":1,"maximum":9007199254740991},"grantedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["credentialId","capabilities","revision","grantedAtMs"]}',
  SessionSharesCursor:
    '{"type":["object"],"additionalProperties":false,"properties":{"grantedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"credentialId":{"type":["string"],"minLength":1,"maxLength":256}},"required":["grantedAtMs","credentialId"]}',
  SessionToolPolicy:
    '{"type":["object"],"additionalProperties":false,"properties":{"preset":{"$ref":"SessionToolPreset"},"allow":{"type":["array"],"maxItems":16,"items":{"type":["string"],"minLength":1,"maxLength":48,"x-utf8MaxBytes":48}},"deny":{"type":["array"],"maxItems":16,"items":{"type":["string"],"minLength":1,"maxLength":48,"x-utf8MaxBytes":48}}},"required":[]}',
  SessionToolPreset:
    '{"type":["string"],"enum":["read_only_tools","no_shell","ask_everything","all"]}',
  ShareAccessLevel: '{"type":["string"],"enum":["read","comment","use"]}',
  ShareCandidateOrganization:
    '{"type":["object"],"additionalProperties":false,"properties":{"organization":{"$ref":"DirectoryOrganization"},"people":{"type":["array"],"maxItems":128,"items":{"$ref":"ShareCandidatePerson"}},"teams":{"type":["array"],"maxItems":256,"items":{"$ref":"ShareCandidateOutsideTeam"}}},"required":["organization","people","teams"]}',
  ShareCandidateOutsideTeam:
    '{"type":["object"],"additionalProperties":false,"properties":{"id":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"name":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256}},"required":["id","name"]}',
  ShareCandidatePerson:
    '{"type":["object"],"additionalProperties":false,"properties":{"id":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128},"name":{"$ref":"PersonName"}},"required":["id","name"]}',
  ShareCandidateTeam:
    '{"type":["object"],"additionalProperties":false,"properties":{"id":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"name":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"people":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["id","name","people"]}',
  ShareChangeResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"applied":{"type":["boolean"]},"revision":{"type":["integer"],"minimum":1,"maximum":9007199254740991}},"required":["requestId","applied"]}',
  ShareOfferView:
    '{"type":["object"],"additionalProperties":false,"properties":{"offerId":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64},"gatewayKey":{"type":["string"],"pattern":"^[0-9a-f]{64}$","minLength":64,"maxLength":64,"x-utf8MaxBytes":64},"relay":{"type":["string"],"minLength":1,"maxLength":255,"x-utf8MaxBytes":255},"from":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"subject":{"$ref":"OfferSubject"},"title":{"type":["string"],"minLength":1,"maxLength":200,"x-utf8MaxBytes":200},"offeredAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["offerId","gatewayKey","from","subject","offeredAtMs"]}',
  ShareOffersCreateResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"offerId":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64}},"required":["offerId"]}',
  ShareOffersListResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"items":{"type":["array"],"maxItems":1024,"items":{"$ref":"ShareOfferView"}}},"required":["items"]}',
  ShareReceivedCursor:
    '{"type":["object"],"additionalProperties":false,"properties":{"resource":{"$ref":"SharedResourceRef"},"subject":{"$ref":"ShareSubjectRef"}},"required":["resource","subject"]}',
  ShareSubjectRef:
    '{"type":["object"],"additionalProperties":false,"properties":{"kind":{"type":["string"],"enum":["person","group"]},"id":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"organizationId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256}},"required":["kind","id"]}',
  ShareView:
    '{"type":["object"],"additionalProperties":false,"properties":{"resource":{"$ref":"SharedResourceRef"},"owner":{"$ref":"WorkOwner"},"title":{"type":["string"],"maxLength":512,"x-utf8MaxBytes":512},"lead":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"subject":{"$ref":"ShareSubjectRef"},"access":{"$ref":"ShareAccessLevel"},"endsAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"sharedBy":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"sharedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"revision":{"type":["integer"],"minimum":1,"maximum":9007199254740991}},"required":["resource","subject","access","sharedBy","sharedAtMs","revision"]}',
  SharedResourceRef:
    '{"type":["object"],"additionalProperties":false,"properties":{"kind":{"type":["string"],"enum":["project","session","issue"]},"id":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256}},"required":["kind","id"]}',
  SharesGetCandidatesResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"people":{"type":["array"],"maxItems":128,"items":{"$ref":"OwnerPerson"}},"teams":{"type":["array"],"maxItems":256,"items":{"$ref":"ShareCandidateTeam"}},"elsewhere":{"type":["array"],"maxItems":256,"items":{"$ref":"ShareCandidateOrganization"}},"complete":{"type":["boolean"]}},"required":["people","teams","complete"]}',
  SharesListReceivedResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"items":{"type":["array"],"maxItems":32,"items":{"$ref":"ShareView"}},"serverNowMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"next":{"$ref":"ShareReceivedCursor"}},"required":["items","serverNowMs"]}',
  SharesListResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"items":{"type":["array"],"maxItems":64,"items":{"$ref":"ShareView"}},"serverNowMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["items","serverNowMs"]}',
  SharesListSessionsResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"items":{"type":["array"],"maxItems":200,"items":{"$ref":"SessionSummary"}},"complete":{"type":["boolean"]}},"required":["items","complete"]}',
  TeamConnector:
    '{"type":["object"],"additionalProperties":false,"properties":{"connectorId":{"type":["string"],"pattern":"^cn_[a-z2-7]{10}$","minLength":13,"maxLength":13},"ownerId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"kind":{"$ref":"ConnectorKind"},"name":{"type":["string"],"minLength":1,"maxLength":80},"url":{"type":["string"],"maxLength":2048},"installationId":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"status":{"$ref":"ConnectorStatus"},"generation":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"attachedTo":{"type":["array"],"maxItems":256,"items":{"type":["string"],"pattern":"^pf_[a-z2-7]{10}$","minLength":13,"maxLength":13}}},"required":["connectorId","ownerId","kind","name","status","attachedTo"]}',
  TeamProfileModel:
    '{"type":["object"],"additionalProperties":false,"properties":{"agent":{"type":["string"],"enum":["claude","codex"]},"modelId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"displayName":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256}},"required":["agent","modelId","displayName"]}',
  VisitorOffer:
    '{"type":["object"],"additionalProperties":false,"properties":{"organization":{"$ref":"DirectoryOrganization"},"subject":{"$ref":"ShareSubjectRef"},"offerRevision":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["organization","subject","offerRevision"]}',
  VisitorsAttestResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"statement":{"type":["string"],"minLength":1,"maxLength":16384,"x-utf8MaxBytes":16384},"untilMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"origin":{"type":["string"],"minLength":1,"maxLength":2048,"x-utf8MaxBytes":2048},"serverNowMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["statement","untilMs","origin","serverNowMs"]}',
  VisitorsListOffersResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"items":{"type":["array"],"maxItems":256,"items":{"$ref":"VisitorOffer"}},"serverNowMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"complete":{"type":["boolean"]}},"required":["items","serverNowMs","complete"]}',
}
export const areaEventPayloads: Readonly<Record<string, readonly string[] | null>> = {}
export const areaMethodResults: Readonly<Record<string, readonly string[]>> = {
  "credentials.issue": ["IssuedCredentialResult", "CredentialsIssueResult"],
  "credentials.issueForWindow": ["IssuedCredentialResult"],
  "credentials.list": ["CredentialsListResult"],
  "credentials.revoke": ["CredentialsRevokeResult"],
  "groups.list": ["GroupsListResult"],
  "groups.listMembers": ["GroupsListMembersResult"],
  "groups.create": ["GroupChangeResult"],
  "people.rename": ["PeopleRenameResult"],
  "organization.getMembershipSource": ["OrganizationGetMembershipSourceResult"],
  "invites.create": ["InvitesCreateResult"],
  "invites.list": ["InvitesListResult"],
  "invites.revoke": ["PersonChangeResult"],
  "people.remove": ["PersonChangeResult"],
  "people.restore": ["PersonChangeResult"],
  "people.setRole": ["PersonChangeResult"],
  "groups.rename": ["GroupChangeResult"],
  "groups.move": ["GroupChangeResult"],
  "groups.delete": ["GroupChangeResult"],
  "groups.addMember": ["GroupChangeResult"],
  "groups.removeMember": ["GroupChangeResult"],
  "credentials.createLoginCode": ["CredentialsCreateLoginCodeResult"],
  "grants.follow": ["EmptyResult"],
  "grants.set": ["GrantsSetResult"],
  "grants.revoke": ["SessionMutationResult"],
  "grants.list": ["GrantsListResult"],
  "linkedFolders.add": ["LinkedFolder"],
  "linkedFolders.remove": ["EmptyResult"],
  "linkedFolders.list": ["LinkedFolderList"],
  "folderAsks.answer": ["EmptyResult"],
  "folderGrants.set": ["FolderGrantsSetResult"],
  "folderGrants.revoke": ["FolderGrantsRevokeResult"],
  "folderGrants.list": ["FolderGrantsListResult"],
  "owners.set": ["OwnersSetResult"],
  "owners.list": ["OwnersListResult"],
  "owners.listPeople": ["OwnersListPeopleResult"],
  "shares.set": ["ShareChangeResult"],
  "shares.revoke": ["ShareChangeResult"],
  "shares.list": ["SharesListResult"],
  "shares.listReceived": ["SharesListReceivedResult"],
  "shares.listSessions": ["SharesListSessionsResult"],
  "shares.getCandidates": ["SharesGetCandidatesResult"],
  "organization.listKeys": ["OrganizationListKeysResult"],
  "organization.attestGateway": ["OrganizationStatementResult"],
  "organization.attestGuest": ["OrganizationStatementResult"],
  "shareOffers.create": ["ShareOffersCreateResult"],
  "shareOffers.revoke": ["EmptyResult"],
  "shareOffers.list": ["ShareOffersListResult"],
  "organization.link": ["OrganizationLinkStatusResult"],
  "organization.proveGateway": ["OrganizationProveGatewayResult"],
  "organization.unlink": ["OrganizationUnlinkResult"],
  "enterprise.get": ["EnterpriseGetResult"],
  "enterprise.leave": ["EnterpriseLeaveResult"],
  "enterprise.getInvite": ["EnterpriseGetInviteResult"],
  "enterprise.getWaitingInvite": ["EnterpriseGetWaitingInviteResult"],
  "enterprise.join": ["EnterpriseJoinResult"],
  "enterprise.renewLink": ["EnterpriseRevisionResult"],
  "enterprise.listInvites": ["EnterpriseListInvitesResult"],
  "enterprise.listAdmins": ["EnterpriseListAdminsResult"],
  "enterprise.prepareChange": ["EnterprisePrepareChangeResult"],
  "enterprise.createInvite": ["EnterpriseCreateInviteResult"],
  "enterprise.revokeInvite": ["EnterpriseRevisionResult"],
  "enterprise.removeOrganization": ["EnterpriseRevisionResult"],
  "enterprise.setPolicy": ["EnterpriseRevisionResult"],
  "enterprise.setIdentity": ["EnterpriseRevisionResult"],
  "enterprise.setAdmins": ["EnterpriseRevisionResult"],
  "enterprise.renamePerson": ["EnterpriseRevisionResult"],
  "enterprise.suspendPerson": ["EnterpriseRevisionResult"],
  "enterprise.removePerson": ["EnterpriseRevisionResult"],
  "enterprise.restorePerson": ["EnterpriseRevisionResult"],
  "enterprise.listPeople": ["EnterpriseListPeopleResult"],
  "organization.getPolicy": ["OrganizationGetPolicyResult"],
  "organization.setPolicy": ["OrganizationSetPolicyResult"],
  "enterprise.searchPeople": ["EnterpriseSearchPeopleResult"],
  "enterprise.listTeams": ["EnterpriseListTeamsResult"],
  "organization.getLink": ["OrganizationLinkStatusResult"],
  "guests.refresh": ["GuestsRefreshResult"],
  "guests.getKey": ["GuestsGetKeyResult"],
  "guests.dial": ["GuestsDialResult"],
  "guests.hangUp": ["EmptyResult"],
  "visitors.attest": ["VisitorsAttestResult"],
  "visitors.listOffers": ["VisitorsListOffersResult"],
  "agentProfiles.list": ["AgentProfilesListResult"],
  "agentProfiles.save": ["ProfileChangeResult"],
  "agentProfiles.delete": ["ProfileChangeResult"],
  "agentProfiles.addConnector": ["ProfileChangeResult"],
  "agentProfiles.removeConnector": ["ProfileChangeResult"],
  "connectors.list": ["ConnectorsListResult"],
  "connectors.create": ["ConnectorChangeResult"],
  "connectors.delete": ["ConnectorChangeResult"],
  "connectors.authorize": ["ConnectorsAuthorizeResult"],
  "connectors.revoke": ["ConnectorChangeResult"],
  "githubApp.get": ["GithubAppGetResult"],
  "githubApp.register": ["GithubAppRegisterResult"],
}
export const areaMethodChanges = { "grants.follow": "GrantFollowed" } as const
export const areaMethodErrors: Readonly<Record<string, readonly string[]>> = {
  "credentials.issue": [
    "credential_capacity",
    "credential_conflict",
    "credential_store_unavailable",
    "display_name_required",
  ],
  "credentials.issueForWindow": [
    "credential_capacity",
    "credential_conflict",
    "credential_not_found",
    "credential_store_unavailable",
  ],
  "credentials.list": ["credential_store_unavailable"],
  "credentials.revoke": [
    "audit_unavailable",
    "credential_capacity",
    "credential_conflict",
    "credential_not_found",
    "credential_store_unavailable",
  ],
  "groups.list": [],
  "groups.listMembers": ["group_not_found"],
  "groups.create": [
    "group_parent_not_found",
    "group_too_deep",
    "group_member_not_found",
    "group_limit_reached",
  ],
  "people.rename": ["person_not_found", "person_limit_reached"],
  "organization.getMembershipSource": [],
  "invites.create": [
    "person_limit_reached",
    "membership_managed_by_provider",
    "person_standing_conflict",
  ],
  "invites.list": ["membership_managed_by_provider"],
  "invites.revoke": [
    "person_limit_reached",
    "membership_managed_by_provider",
    "invite_not_found",
    "person_standing_conflict",
  ],
  "people.remove": [
    "person_not_found",
    "person_limit_reached",
    "membership_managed_by_provider",
    "person_standing_conflict",
    "person_last_admin",
  ],
  "people.restore": [
    "person_not_found",
    "person_limit_reached",
    "membership_managed_by_provider",
    "person_standing_conflict",
  ],
  "people.setRole": [
    "person_not_found",
    "person_limit_reached",
    "membership_managed_by_provider",
    "person_standing_conflict",
    "person_last_admin",
  ],
  "groups.rename": ["group_not_found", "group_member_not_found", "group_limit_reached"],
  "groups.move": [
    "group_not_found",
    "group_parent_not_found",
    "group_root_fixed",
    "group_cycle",
    "group_too_deep",
    "group_member_not_found",
    "group_limit_reached",
  ],
  "groups.delete": [
    "group_not_found",
    "group_root_fixed",
    "group_has_children",
    "group_owns_resources",
    "group_has_shares",
    "group_member_not_found",
    "group_limit_reached",
  ],
  "groups.addMember": [
    "group_not_found",
    "group_root_fixed",
    "group_member_exists",
    "group_member_not_found",
    "group_limit_reached",
  ],
  "groups.removeMember": [
    "group_not_found",
    "group_root_fixed",
    "group_not_member",
    "group_member_not_found",
    "group_limit_reached",
  ],
  "credentials.createLoginCode": ["browser_login_codes_full"],
  "grants.follow": ["follow_limit_reached"],
  "grants.set": [
    "capabilities_refused",
    "session_deleted",
    "session_not_found",
    "device_not_paired",
  ],
  "grants.revoke": ["session_deleted", "session_not_found"],
  "grants.list": ["session_deleted", "session_not_found"],
  "linkedFolders.add": [
    "too_many_folders",
    "not_a_folder",
    "path_not_found",
    "folder_not_supported",
  ],
  "linkedFolders.remove": [],
  "linkedFolders.list": [],
  "folderAsks.answer": [
    "too_many_folders",
    "folder_ask_gone",
    "not_a_folder",
    "path_not_found",
    "folder_not_supported",
  ],
  "folderGrants.set": [
    "not_a_folder",
    "path_not_found",
    "device_not_paired",
    "folder_not_supported",
  ],
  "folderGrants.revoke": ["device_not_paired"],
  "folderGrants.list": [],
  "owners.set": ["project_holds_issues", "owner_required", "profile_not_usable"],
  "owners.list": [],
  "owners.listPeople": [],
  "shares.set": ["share_not_found", "share_subject_not_found", "share_limit_reached"],
  "shares.revoke": ["share_not_found"],
  "shares.list": ["share_not_found"],
  "shares.listReceived": [],
  "shares.listSessions": [],
  "shares.getCandidates": [],
  "organization.listKeys": [],
  "organization.attestGateway": [
    "gateway_proof_invalid",
    "not_a_member",
    "offer_limit_reached",
  ],
  "organization.attestGuest": ["no_offer", "not_a_member", "offer_limit_reached"],
  "shareOffers.create": [
    "not_a_member",
    "not_registered",
    "offer_limit_reached",
    "subject_not_found",
  ],
  "shareOffers.revoke": ["not_a_member", "offer_limit_reached", "offer_not_found"],
  "shareOffers.list": ["not_a_member"],
  "organization.link": [
    "organization_mismatch",
    "person_mismatch",
    "statement_bad_signature",
    "statement_expired",
    "statement_malformed",
    "statement_not_yet_valid",
    "statement_older",
    "statement_other_gateway",
    "statement_other_key",
    "statement_other_organization",
    "statement_too_long",
    "statement_unknown_signer",
    "statement_wrong_kind",
  ],
  "organization.proveGateway": ["organization_mismatch", "person_mismatch"],
  "organization.unlink": [],
  "enterprise.get": [],
  "enterprise.leave": [
    "enterprise_of_one",
    "enterprise_refused",
    "enterprise_publication_too_large",
  ],
  "enterprise.getInvite": ["invite_token_invalid"],
  "enterprise.getWaitingInvite": [],
  "enterprise.join": ["invite_token_invalid", "enterprise_refused"],
  "enterprise.renewLink": ["invite_token_invalid"],
  "enterprise.listInvites": [],
  "enterprise.listAdmins": [],
  "enterprise.prepareChange": [],
  "enterprise.createInvite": ["enterprise_refused", "enterprise_sign_in_required"],
  "enterprise.revokeInvite": ["enterprise_refused", "enterprise_sign_in_required"],
  "enterprise.removeOrganization": ["enterprise_refused", "enterprise_sign_in_required"],
  "enterprise.setPolicy": ["enterprise_refused", "enterprise_sign_in_required"],
  "enterprise.setIdentity": ["enterprise_refused", "enterprise_sign_in_required"],
  "enterprise.setAdmins": ["enterprise_refused", "enterprise_sign_in_required"],
  "enterprise.renamePerson": ["enterprise_refused", "enterprise_sign_in_required"],
  "enterprise.suspendPerson": ["enterprise_refused", "enterprise_sign_in_required"],
  "enterprise.removePerson": ["enterprise_refused", "enterprise_sign_in_required"],
  "enterprise.restorePerson": ["enterprise_refused", "enterprise_sign_in_required"],
  "enterprise.listPeople": ["enterprise_refused"],
  "organization.getPolicy": [],
  "organization.setPolicy": ["organization_policy_limit_reached"],
  "enterprise.searchPeople": ["directory_view_too_old", "page_expired"],
  "enterprise.listTeams": ["directory_view_too_old"],
  "organization.getLink": [],
  "guests.refresh": [
    "guest_ended",
    "not_a_guest",
    "statement_bad_signature",
    "statement_expired",
    "statement_malformed",
    "statement_not_yet_valid",
    "statement_older",
    "statement_other_gateway",
    "statement_other_key",
    "statement_other_organization",
    "statement_too_long",
    "statement_unknown_signer",
    "statement_wrong_kind",
  ],
  "guests.getKey": ["organization_not_linked"],
  "guests.dial": [
    "guest_limit_reached",
    "organization_not_linked",
    "statement_bad_signature",
    "statement_expired",
    "statement_malformed",
    "statement_not_yet_valid",
    "statement_other_gateway",
    "statement_other_key",
    "statement_other_organization",
    "statement_too_long",
    "statement_unknown_signer",
    "statement_wrong_kind",
  ],
  "guests.hangUp": ["organization_not_linked"],
  "visitors.attest": [
    "not_active_member",
    "not_a_person",
    "sharing_in_off",
    "target_has_no_origin",
    "target_not_joined",
    "view_too_old",
  ],
  "visitors.listOffers": ["not_a_person", "sharing_in_off", "view_too_old"],
  "agentProfiles.list": [],
  "agentProfiles.save": [
    "profile_not_found",
    "profile_owner_not_found",
    "profile_agent_unsupported",
    "profile_model_unknown",
    "profile_limit_reached",
  ],
  "agentProfiles.delete": ["profile_not_found", "profile_in_use"],
  "agentProfiles.addConnector": [
    "profile_not_found",
    "connector_not_found",
    "connector_not_attachable",
    "profile_limit_reached",
  ],
  "agentProfiles.removeConnector": ["profile_not_found"],
  "connectors.list": [],
  "connectors.create": [
    "connector_not_found",
    "connector_owner_not_found",
    "connector_url_invalid",
    "connector_limit_reached",
    "github_app_not_registered",
    "github_app_unavailable",
    "github_installation_unknown",
  ],
  "connectors.delete": ["connector_not_found", "connector_in_use"],
  "connectors.authorize": [
    "connector_not_found",
    "connector_registration_unsupported",
    "connector_discovery_failed",
    "connector_limit_reached",
  ],
  "connectors.revoke": ["connector_not_found"],
  "githubApp.get": ["github_app_unavailable"],
  "githubApp.register": ["github_app_unavailable"],
}
