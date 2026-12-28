def build(codes, transport):
    def obj(props, required=None):
        return {"type":"object","properties":props,"required":sorted(required if required is not None else props.keys()),"additionalProperties":False}
    ref=lambda n:{"$ref":f"#/$defs/{n}"}
    arr=lambda item,mx=None,mn=None,uniq=False:{**{"type":"array","items":item},**({"maxItems":mx} if mx is not None else {}),**({"minItems":mn} if mn is not None else {}),**({"uniqueItems":True} if uniq else {})}
    token={"type":"string","minLength":1,"maxLength":128,"pattern":"^[A-Za-z0-9_.:-]+$"}
    text255={"type":"string","minLength":1,"maxLength":255,"pattern":"^\\S([\\s\\S]*\\S)?$"}
    personname={"type":"string","minLength":1,"maxLength":64,"pattern":"^\\S([\\s\\S]*\\S)?$","description":"nessa_auth::domain::PersonName: 1 to 64 characters with no surrounding whitespace or control characters."}
    orgname={"type":"string","minLength":1,"maxLength":64,"pattern":"^\\S([\\s\\S]*\\S)?$","description":"nessa_enterprise::domain::OrgName: 1 to 64 characters with no surrounding whitespace or control characters."}
    teamname={"type":"string","minLength":1,"maxLength":80,"pattern":"^\\S([\\s\\S]*\\S)?$","description":"nessa_auth::domain::GroupName: 1 to 80 characters with no surrounding whitespace or control characters."}
    defs={
     "EnterpriseId":{**token,"description":"Opaque, minted with the enterprise (nessa_enterprise::domain::EnterpriseId)."},
     "InviteId":{**token,"description":"Opaque, minted with the invite."},
     "PersonId":{"type":"string","pattern":"^pe_[a-z2-7]{26}$","description":"Derived from the sign-in the person was first seen with: pe_ and 26 lowercase base32 characters."},
     "OrganizationId":{"type":"string","minLength":1,"maxLength":256,"pattern":"^\\S([\\s\\S]*\\S)?$","description":"nessa_auth::domain::OrganizationId: no surrounding whitespace, at most 256 bytes; the decoder also refuses control characters."},
     "GroupId":{"type":"string","minLength":1,"maxLength":256,"pattern":"^\\S([\\s\\S]*\\S)?$"},
     "PersonName":personname,
     "OrgName":orgname,
     "EnterpriseName":{**orgname,"description":"nessa_enterprise::domain::EnterpriseName: 1 to 64 characters with no surrounding whitespace or control characters."},
     "TeamName":teamname,
     "Revision":{"type":"integer","minimum":1,"maximum":9007199254740991,"description":"One sequence per enterprise; every commit takes the next."},
     "Counter":{"type":"integer","minimum":1,"maximum":9007199254740991},
     "Milliseconds":{"type":"integer","minimum":0,"maximum":9007199254740991},
     "Email":{"type":"string","minLength":3,"maxLength":254,"pattern":"^[^@\\s]+@[^@\\s]+$","description":"An address the provider marked verified; the decoder lower-cases it."},
     "DeviceKey":{"type":"string","pattern":"^[A-Za-z0-9_-]{43}$","description":"A 32-byte Ed25519 public key, base64url without padding."},
     "Signature":{"type":"string","pattern":"^[A-Za-z0-9_-]{86}$","description":"A 64-byte Ed25519 signature, base64url without padding."},
     "Origin":{"type":"string","minLength":8,"maxLength":2048,"pattern":"^[Hh][Tt][Tt][Pp][Ss]?://","description":"An http or https origin with no path, as nessa_types::http_origin::HttpOrigin parses it."},
     "Keys":arr(ref("DeviceKey"),4,1,True),
     "Rotation":{**obj({"from":ref("DeviceKey"),"to":ref("DeviceKey"),"signature":ref("Signature")}),"description":"The authority's view signing key replaced: from the key it replaces to one new key, signed by `from` over the canonical bytes of {from, to} under the domain nessa-enterprise-rotation/v1 (nessa_enterprise::infrastructure::signer)."},
     "Binding":obj({"issuer":text255,"client":text255,"subject":text255}),
     "Directory":{"enum":["listed","hidden"]},
     "Sharing":{"enum":["on","off"]},
     "OrgPolicy":obj({"directory":ref("Directory"),"sharingOut":ref("Sharing"),"sharingIn":ref("Sharing")}),
     "MembershipSource":{"enum":["tokenClaim","roster","feed","listing"]},
     "IdentitySource":obj({"issuer":text255,"client":text255,"membership":ref("MembershipSource")}),
     "Standing":{"enum":["active","suspended","removed"]},
     "OrgState":{"enum":["joined","leaving","left"]},
     "ShareSubject":{"oneOf":[
       obj({"kind":{"const":"person"},"person":ref("PersonId")}),
       obj({"kind":{"const":"team"},"organization":ref("OrganizationId"),"group":ref("GroupId")})]},
     "Team":obj({"group":ref("GroupId"),"name":ref("TeamName")}),
     "TeamMembers":obj({"group":ref("GroupId"),"members":arr(ref("PersonId"),10000,None,True)}),
     "OrgPublication":obj({"organization":ref("OrganizationId"),"revision":ref("Counter"),"policy":{"oneOf":[ref("OrgPolicy"),{"type":"null"}]},
       "members":arr(ref("PersonId"),10000,None,True),"admins":arr(ref("PersonId"),10000,None,True),"teams":arr(ref("Team"),1000,None,True),"teamMembers":arr(ref("TeamMembers"),1000,None,True),
       "needs":arr(ref("ShareSubject"),10000,None,True),"keys":ref("Keys"),"origin":{"oneOf":[ref("Origin"),{"type":"null"}]}}),
     "JoiningPerson":obj({"person":ref("PersonId"),"binding":ref("Binding"),"standing":ref("Standing")}),
     "Acceptance":obj({"invite":ref("InviteId"),"enterprise":ref("EnterpriseId"),"organization":ref("OrganizationId"),"currentEnterprise":ref("EnterpriseId"),
       "keys":ref("Keys"),"origin":{"oneOf":[ref("Origin"),{"type":"null"}]},"people":arr(ref("JoiningPerson"),10000,None,True),"acceptedBy":ref("PersonId")}),
     "AdminChange":{"oneOf":[
       obj({"kind":{"const":"invite"},"organizationName":ref("OrgName"),"expiresAtMs":ref("Milliseconds")}),
       obj({"kind":{"const":"withdrawInvite"},"invite":ref("InviteRef")}),
       obj({"kind":{"const":"removeOrg"},"organization":ref("OrganizationId")}),
       obj({"kind":{"const":"setPolicy"},"policy":ref("OrgPolicy")}),
       obj({"kind":{"const":"setIdentity"},"identity":ref("IdentitySource")}),
       obj({"kind":{"const":"setAdmins"},"admins":arr(ref("PersonId"),64,None,True)}),
       obj({"kind":{"const":"rename"},"person":ref("PersonId"),"displayName":ref("PersonName")}),
       obj({"kind":{"const":"suspend"},"person":ref("PersonId")}),
       obj({"kind":{"const":"restore"},"person":ref("PersonId")}),
       obj({"kind":{"const":"remove"},"person":ref("PersonId")}),
       obj({"kind":{"const":"recoverAdmin"},"organization":ref("OrganizationId"),"person":ref("PersonId")})]},
     "RequestId":{"type":"string","minLength":1,"maxLength":64},
     "InviteRef":{"type":"string","pattern":"^[0-9A-HJKMNP-TV-Z]{25}[048CGMRW]$","description":"First 16 bytes of SHA-256(nessa-invite-ref/v1 || inviteId) in uppercase Crockford base32."},
     "Fingerprint":{"type":"string","pattern":"^[0-9A-HJKMNP-TV-Z]{4}(-[0-9A-HJKMNP-TV-Z]{4}){3}$","description":"First 10 bytes of SHA-256(nessa-invite-fingerprint/v1 || enterprise || viewKey || tlsRootSha256) in uppercase Crockford base32 as four groups of four."},
     "InviteToken":{"type":"string","minLength":1,"maxLength":4096,"description":"Unsigned invite token: NESSA-INVITE-1. followed by base64url(no pad) of canonical InviteTokenBody."},
     "InviteTokenAuthority":obj({"origin":ref("Origin"),"tlsRootSha256":ref("Digest")}),
     "InviteTokenBody":obj({"v":{"const":1},"enterprise":ref("EnterpriseId"),"enterpriseName":ref("EnterpriseName"),"invite":ref("InviteId"),"organizationName":ref("OrgName"),"expiresAtMs":ref("Milliseconds"),"issuedAtMs":ref("Milliseconds"),"authority":ref("InviteTokenAuthority"),"viewKey":ref("DeviceKey")}),
     "FrameProof":{**obj({"statement":{"type":"string","minLength":1,"maxLength":16384},"nonce":ref("Nonce")}),"description":"The caller proof every request carries (contracts section 6): an enterprise-call statement sealed by an organization key over the claim, and the claim's nonce."},
    }
    def req(method, params):
        return obj({"id":ref("RequestId"),"method":{"const":method},"params":params,"proof":ref("FrameProof")})
    defs["Request"]={"oneOf":[
     req("enterprise.view",obj({"organization":ref("OrganizationId"),"after":obj({"enterprise":ref("EnterpriseId"),"revision":ref("Revision"),"issuedAtMs":ref("Milliseconds")})},["organization"])),
     req("enterprise.publish",obj({"publication":ref("OrgPublication")})),
     req("enterprise.join",obj({"acceptance":ref("Acceptance")})),
     req("enterprise.leave",obj({"organization":ref("OrganizationId")})),
     req("enterprise.person.bind",obj({"binding":ref("Binding"),"email":ref("Email"),"displayName":ref("PersonName")},["binding","displayName"])),
     req("enterprise.offer",obj({"subject":ref("ShareSubject"),"offerRevision":ref("Counter")})),
     req("enterprise.withdrawOffer",obj({"subject":ref("ShareSubject"),"offerRevision":ref("Counter")})),
     req("enterprise.admin",obj({"session":{"type":"string","minLength":1,"maxLength":8192},"expectedRevision":ref("Revision"),"change":ref("AdminChange")})),
     req("enterprise.admin.people",obj({"person":ref("PersonId"),"query":{"type":"string","maxLength":256},"after":ref("PersonId"),"standing":ref("Standing")},["person"])),
    ]}
    defs["ProviderRole"]={"enum":["admin","member"]}
    defs["Person"]=obj({"id":ref("PersonId"),"bindings":arr(ref("Binding"),16,1,True),"email":{"oneOf":[ref("Email"),{"type":"null"}]},"displayName":ref("PersonName"),"standing":ref("Standing"),"awaitsListing":{"const":True,"description":"Only on a suspended person the identity provider has never listed; left out for everyone else."},"providerRole":{"oneOf":[ref("ProviderRole"),{"type":"null"}]},"changedAt":ref("Revision")},["id","bindings","email","displayName","standing","providerRole","changedAt"])
    defs["AdminPersonOrg"]=obj({"organization":ref("OrganizationId"),"name":ref("OrgName")})
    defs["AdminPerson"]=obj({"person":ref("PersonId"),"name":ref("PersonName"),"email":{"oneOf":[ref("Email"),{"type":"null"}]},"standing":ref("Standing"),"organizations":arr(ref("AdminPersonOrg"),None,None,True)})
    defs["OrgEntry"]=obj({"organization":ref("OrganizationId"),"name":ref("OrgName"),"keys":ref("Keys"),"origin":{"oneOf":[ref("Origin"),{"type":"null"}]},"state":ref("OrgState"),"effectivePolicy":ref("OrgPolicy")})
    defs["Membership"]=obj({"person":ref("PersonId"),"organization":ref("OrganizationId")})
    defs["ViewTeam"]=obj({"organization":ref("OrganizationId"),"group":ref("GroupId"),"name":ref("TeamName")})
    defs["ViewTeamMembers"]=obj({"organization":ref("OrganizationId"),"group":ref("GroupId"),"members":arr(ref("PersonId"),10000,None,True)})
    defs["ViewOffer"]=obj({"resourceOrg":ref("OrganizationId"),"subject":ref("ShareSubject"),"offerRevision":ref("Counter")})
    defs["ViewInvite"]=obj({"invite":ref("InviteRef"),"organizationName":ref("OrgName"),"issuedBy":{"oneOf":[ref("PersonId"),{"type":"null"}]},"expiresAtMs":ref("Milliseconds")})
    defs["Recovery"]=obj({"organization":ref("OrganizationId"),"person":ref("PersonId"),"atRevision":ref("Revision"),"requestedBy":ref("PersonId")})
    defs["EnterpriseView"]=obj({"enterprise":ref("EnterpriseId"),"name":ref("EnterpriseName"),"ofOne":{"type":"boolean","description":"True for an enterprise of one, derived from who administers the enterprise (the organization's own admins); never stored."},"organization":ref("OrganizationId"),"revision":ref("Revision"),"issuedAtMs":ref("Milliseconds"),"maxAgeMs":ref("Milliseconds"),
      "identity":ref("IdentitySource"),"directoryCaughtUp":{"type":"boolean"},"policy":ref("OrgPolicy"),"orgs":arr(ref("OrgEntry"),None,None,True),"people":arr(ref("Person"),None,None,True),"memberships":arr(ref("Membership"),None,None,True),"carried":arr(ref("PersonId"),None,None,True),"admins":arr(ref("PersonId"),10000,None,True),
      "teams":arr(ref("ViewTeam"),None,None,True),"teamMembers":arr(ref("ViewTeamMembers"),None,None,True),"offers":arr(ref("ViewOffer"),None,None,True),"recovery":{"oneOf":[ref("Recovery"),{"type":"null"}]},
      "authorityTlsRoots":arr(ref("Digest"),2,1,True),"invites":arr(ref("ViewInvite"),None,None,True)})
    refusals=list(codes)
    defs["ErrorCode"]={"enum":refusals+transport,"description":"A refusal of nessa_enterprise::domain::Refusal by its code, or conflict (the expected revision is not the stored one: read again), unknown_enterprise, busy (still conflicting after the authority's own retries), unavailable (the store could not write the change and its audit together, so nothing was committed), malformed, unauthenticated (the caller proof is missing, bad, expired, replayed, or made for another channel, authority, organization or request), session_invalid (an admin's ID token is missing, bad, expired, from another sign-in source, made for another change, or names a person who is not an Active member of the relaying organization)."}
    defs["Result"]={"oneOf":[
     obj({"kind":{"const":"view"},"view":ref("EnterpriseView"),"signature":{**ref("Signature"),"description":"Signed by the authority's current key over the canonical bytes of `view` (see Signing) under the domain nessa-enterprise-view/v1."},"rotations":{**arr(ref("Rotation"),8),"description":"The rotations the authority keeps, oldest first (nessa_enterprise::domain::MAX_KEPT_ROTATIONS)."}}),
     obj({"kind":{"const":"notModified"}}),
     obj({"kind":{"const":"committed"},"revision":ref("Revision")}),
     obj({"kind":{"const":"invited"},"revision":ref("Revision"),"invite":ref("InviteRef"),"token":ref("InviteToken")}),
     obj({"kind":{"const":"unchanged"}}),
     obj({"kind":{"const":"bound"},"person":ref("PersonId"),"revision":ref("Revision")}),
     obj({"kind":{"const":"people"},"people":arr(ref("AdminPerson"),32),"after":{"oneOf":[ref("PersonId"),{"type":"null"}]}})]}
    defs["Response"]={"oneOf":[
     obj({"id":ref("RequestId"),"result":ref("Result")}),
     obj({"id":ref("RequestId"),"error":obj({"code":ref("ErrorCode"),"message":{"type":"string","maxLength":1024}})})]}
    defs["WireCase"]=obj({"name":{"type":"string","minLength":1},"def":{"enum":["Request","Response"]},"value":{},"schema":{"type":"boolean"},"decoder":{"type":"boolean"}})
    defs["SigningCase"]=obj({"name":{"type":"string","minLength":1},"value":{},"canonical":{"type":"string"}})
    defs["Signing"]={"description":"What a signature covers: the value's canonical bytes, UTF-8 JSON with no whitespace, object keys sorted (every key here is ASCII, so byte order is UTF-16 order as in RFC 8785), strings escaped as JSON.stringify escapes them, integers only. The message signed is the signing domain and these bytes, each after its length as 8 bytes big-endian (nessa_secrets SigningDomain), and the signature is Ed25519.","type":"array","items":ref("SigningCase")}
    defs["KnownAnswer"]={**obj({"case":{"type":"string","minLength":1},"seed":{"type":"string","pattern":"^[0-9a-f]{64}$"},"domain":{"type":"string","minLength":1},"public":ref("DeviceKey"),"signature":ref("Signature")}),"description":"An Ed25519 signature made from a fixed test seed over the named signing case under the domain, so any implementation can check its framing and canonical bytes against an independent signer."}
    digest={"type":"string","pattern":"^[A-Za-z0-9_-]{43}$","description":"A SHA-256 digest, base64url without padding."}
    defs["Digest"]=digest
    defs["Nonce"]={"type":"string","pattern":"^[A-Za-z0-9_-]{22}$","description":"16 random bytes, base64url without padding."}
    defs["CallerClaim"]={**obj({"tag":{"const":"nessa-enterprise-caller/v1"},"channel":ref("Digest"),"audience":ref("Origin"),"organization":ref("OrganizationId"),"request":ref("Digest"),"issuedAtMs":ref("Milliseconds"),"nonce":ref("Nonce"),"intent":{"oneOf":[ref("Digest"),{"type":"null"}]}}),"description":"What one call to a served authority is good for (contracts section 6, Caller proof): the claim is SHA-256 of these canonical bytes (see Signing), and an organization key signs it in an enterprise-call statement (nessa_enterprise::infrastructure::caller_proof)."}
    defs["CallerProofCase"]=obj({"name":{"type":"string","minLength":1},"value":ref("CallerClaim"),"canonical":{"type":"string"},"claim":ref("Digest")})
    defs["AdminIntentCase"]={**obj({"name":{"type":"string","minLength":1},"enterprise":ref("EnterpriseId"),"audience":ref("Origin"),"change":ref("AdminChange"),"expectedRevision":ref("Revision"),"canonical":{"type":"string"},"intent":ref("Digest")}),"description":"admin_intent: SHA-256 of the canonical bytes of {tag: nessa-enterprise-admin-intent/v1, enterprise, audience, change} followed by expectedRevision as 8 bytes big-endian; an admin's ID token carries it, base64url, as its nonce."}
    defs["RequestDigestCase"]={**obj({"name":{"type":"string","minLength":1},"value":{},"canonical":{"type":"string"},"request":ref("Digest")}),"description":"A caller proof's request: SHA-256 of the canonical bytes of the frame's id, method and params, the frame without its proof."}
    defs["InviteTokenCase"]=obj({"name":{"type":"string","minLength":1},"body":ref("InviteTokenBody"),"canonical":{"type":"string"},"token":ref("InviteToken"),"inviteRef":ref("InviteRef"),"fingerprint":ref("Fingerprint")})
    defs["Vectors"]=obj({"version":{"const":1},"wire":arr(ref("WireCase")),"signing":ref("Signing"),"knownAnswer":ref("KnownAnswer"),"callerProofs":arr(ref("CallerProofCase"),None,1),"adminIntents":arr(ref("AdminIntentCase"),None,1),"requestDigests":arr(ref("RequestDigestCase"),None,1),"inviteTokens":arr(ref("InviteTokenCase"),None,1)})
    schema={"$schema":"https://json-schema.org/draft/2020-12/schema","$id":"nessa:enterprise/v1",
     "title":"Enterprise above organizations: what an organization gateway and a served enterprise authority send each other",
     "$comment":"File protocol/enterprise/v1.json, owned by E0 (docs/design/enterprise-layer/contracts.md section 6), written with protocol/enterprise/vectors.json by scripts/enterprise-protocol/generate.py; edit the generator, never this file. Every bound here is checked against the Rust constant that owns it in crates/nessa-enterprise/tests/wire.rs. Rust authority: crate nessa-enterprise, module infrastructure::wire (serde, deny_unknown_fields); crates/nessa-enterprise/tests/wire.rs runs protocol/enterprise/vectors.json through that decoder and this schema, and scripts/enterprise-vectors.test.mjs checks the vectors against this schema. The caller is an organization gateway over mutual TLS with its workload identity; every request carries a caller proof (FrameProof) that an organization key signs over this connection, authority, request and nonce, so offer and publish name no caller.",
     "$defs":defs}
    return schema
