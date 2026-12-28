KNOWN_SEED=bytes(range(32)).hex()
KNOWN_PUBLIC="A6EHv_POEL4dcN0Y50vAmWfk1jCbpQ1fHdyGZBJVMbg"
KNOWN_SIGNATURE="pvpswwxAIPR3e2o71XcvmzuRk_TewxECyfTkHHObzXWUJD9IUx7HABQOJt6PZgkdNodKyApl0Liz4RMU1in5AA"


def b64(raw):
    import base64
    return base64.urlsafe_b64encode(raw).decode().rstrip("=")


def canon(value):
    import json
    return json.dumps(value,sort_keys=True,separators=(",",":"),ensure_ascii=False)


def crockford(raw):
    alphabet="0123456789ABCDEFGHJKMNPQRSTVWXYZ"
    out=[]
    acc=0
    bits=0
    for byte in raw:
        acc=(acc<<8)|byte
        bits+=8
        while bits>=5:
            bits-=5
            out.append(alphabet[(acc>>bits)&0x1F])
    if bits>0:
        out.append(alphabet[(acc<<(5-bits))&0x1F])
    return "".join(out)


def invite_ref(invite_id):
    import hashlib
    return crockford(hashlib.sha256(b"nessa-invite-ref/v1"+invite_id.encode("utf-8")).digest()[:16])


def invite_fingerprint(enterprise, view_key_bytes, tls_root_bytes):
    import hashlib
    raw=crockford(hashlib.sha256(b"nessa-invite-fingerprint/v1"+enterprise.encode("utf-8")+view_key_bytes+tls_root_bytes).digest()[:10])
    return f"{raw[0:4]}-{raw[4:8]}-{raw[8:12]}-{raw[12:16]}"


def encode_invite_token(body):
    return "NESSA-INVITE-1."+b64(canon(body).encode("utf-8"))


def build(codes):
    k=lambda b: b64(bytes([b])*32)
    sig=b64(bytes([7])*64)
    pa="pe_"+"a"*26; pb="pe_"+"b"*26
    iref1=invite_ref("i1")
    iref2=invite_ref("i2")
    policy={"directory":"listed","sharingOut":"on","sharingIn":"off"}
    binding={"issuer":"https://sign-in.example","client":"nessa","subject":"sub-1"}
    identity={"issuer":"https://sign-in.example","client":"nessa","membership":"tokenClaim"}
    pub={"organization":"o1","revision":2,"policy":policy,"members":[pa,pb],"admins":[pa],"teams":[{"group":"t1","name":"Design"}],
         "teamMembers":[{"group":"t1","members":[pb]}],"needs":[{"kind":"person","person":pb},{"kind":"team","organization":"o2","group":"t2"}],"keys":[k(1)],"origin":"https://o1.example"}
    acc={"invite":"i1","enterprise":"ent-e","organization":"o1","currentEnterprise":"solo-o1","keys":[k(1),k(2)],"origin":None,"people":[{"person":pa,"binding":binding,"standing":"active"}],"acceptedBy":pa}
    proof={"statement":"e30.c2ln","nonce":b64(bytes([3])*16)}
    token_body={"v":1,"enterprise":"ent-e","enterpriseName":"Acme","invite":"i1","organizationName":"Org Three",
                "expiresAtMs":5000,"issuedAtMs":1000,"authority":{"origin":"https://authority.example","tlsRootSha256":k(9)},"viewKey":k(1)}
    token_str=encode_invite_token(token_body)
    def R(name,method,params,schema=True,decoder=True,rid="1",frame_proof=proof):
        value={"id":rid,"method":method,"params":params}
        if frame_proof is not None:
            value["proof"]=frame_proof
        return {"name":name,"def":"Request","value":value,"schema":schema,"decoder":decoder}
    def A(name,change,schema=True,decoder=True):
        return R(name,"enterprise.admin",{"session":"s","expectedRevision":3,"change":change},schema,decoder)
    view={"enterprise":"ent-e","name":"Acme","ofOne":False,"organization":"o1","revision":4,"issuedAtMs":1000,"maxAgeMs":600000,"identity":identity,"directoryCaughtUp":True,"policy":policy,
     "orgs":[{"organization":"o1","name":"One","keys":[k(1)],"origin":None,"state":"joined","effectivePolicy":policy},
             {"organization":"o2","name":"Two","keys":[k(2)],"origin":"https://o2.example","state":"leaving","effectivePolicy":policy}],
     "people":[{"id":pa,"bindings":[binding],"email":"a@example.com","displayName":"Ada","standing":"active","providerRole":None,"changedAt":2}],
     "memberships":[{"person":pa,"organization":"o1"}],"carried":[pa],"admins":[pa],"teams":[{"organization":"o1","group":"t1","name":"Design"}],
     "teamMembers":[{"organization":"o2","group":"t2","members":[pa]}],
     "offers":[{"resourceOrg":"o2","subject":{"kind":"person","person":pa},"offerRevision":1}],
     "recovery":{"organization":"o1","person":pa,"atRevision":3,"requestedBy":pb},
     "authorityTlsRoots":[k(9)],
     "invites":[{"invite":iref1,"organizationName":"Org Three","issuedBy":pa,"expiresAtMs":5000}]}
    rich={**view,"people":[view["people"][0],{"id":pb,"bindings":[{**binding,"subject":"sub-2"}],"email":None,"displayName":"Zo\u00eb \u65e5\u672c","standing":"removed","providerRole":"admin","changedAt":3}],
     "memberships":[{"person":pa,"organization":"o1"},{"person":pb,"organization":"o1"}],"recovery":None}
    def S(name,value,schema=True,decoder=True):
        return {"name":name,"def":"Response","value":value,"schema":schema,"decoder":decoder}
    cases=[
     R("view from the start","enterprise.view",{"organization":"o1"}),
     R("view after a held view","enterprise.view",{"organization":"o1","after":{"enterprise":"ent-e","revision":4,"issuedAtMs":1000}}),
     R("view after revision zero is refused","enterprise.view",{"organization":"o1","after":{"enterprise":"ent-e","revision":0,"issuedAtMs":1000}},False,False),
     R("view after a bare revision is refused","enterprise.view",{"organization":"o1","after":4},False,False),
     R("view after null is refused","enterprise.view",{"organization":"o1","after":None},False,False),
     R("view after a time past 2^53-1 is refused","enterprise.view",{"organization":"o1","after":{"enterprise":"ent-e","revision":4,"issuedAtMs":9007199254740992}},False,False),
     R("publish","enterprise.publish",{"publication":pub}),
     R("publish with no rule and no origin","enterprise.publish",{"publication":{**pub,"policy":None,"origin":None}}),
     R("publish with an admin who is not a member (the schema cannot say)","enterprise.publish",{"publication":{**pub,"admins":["pe_"+"c"*26]}},True,False),
     R("publish needing its own team (the schema cannot say)","enterprise.publish",{"publication":{**pub,"needs":[{"kind":"team","organization":"o1","group":"t1"}]}},True,False),
     R("publish with five keys is refused","enterprise.publish",{"publication":{**pub,"keys":[k(i) for i in range(5)]}},False,False),
     R("publish with no key is refused","enterprise.publish",{"publication":{**pub,"keys":[]}},False,False),
     R("publish with an origin that has a path (the schema cannot say)","enterprise.publish",{"publication":{**pub,"origin":"https://o1.example/path"}},True,False),
     R("join","enterprise.join",{"acceptance":acc}),
     R("join whose acceptance carries its own proof is refused","enterprise.join",{"acceptance":{**acc,"proof":sig}},False,False),
     R("a frame without a proof is refused","enterprise.view",{"organization":"o1"},False,False,frame_proof=None),
     R("a frame with a short nonce is refused","enterprise.view",{"organization":"o1"},False,False,frame_proof={**proof,"nonce":b64(bytes([3])*15)}),
     R("a frame with a long nonce is refused","enterprise.view",{"organization":"o1"},False,False,frame_proof={**proof,"nonce":b64(bytes([3])*17)}),
     R("a frame with an empty statement is refused","enterprise.view",{"organization":"o1"},False,False,frame_proof={**proof,"statement":""}),
     R("a frame with a 16 KiB statement","enterprise.view",{"organization":"o1"},frame_proof={**proof,"statement":"a"*16384}),
     R("a frame with a statement over 16 KiB is refused","enterprise.view",{"organization":"o1"},False,False,frame_proof={**proof,"statement":"a"*16385}),
     R("a proof with another field is refused","enterprise.view",{"organization":"o1"},False,False,frame_proof={**proof,"extra":1}),
     R("join with the same key twice is refused","enterprise.join",{"acceptance":{**acc,"keys":[k(1),k(1)]}},False,False),
     R("join listing one person twice is refused","enterprise.join",{"acceptance":{**acc,"people":[acc["people"][0],acc["people"][0]]}},False,False),
     R("join listing one person under two bindings (the schema cannot say)","enterprise.join",{"acceptance":{**acc,"people":[acc["people"][0],{"person":pa,"binding":{**binding,"subject":"sub-2"},"standing":"active"}]}},True,False),
     R("join without an origin field is refused","enterprise.join",{"acceptance":{k2:v for k2,v in acc.items() if k2!="origin"}},False,False),
     R("join that does not say who accepted is refused","enterprise.join",{"acceptance":{k2:v for k2,v in acc.items() if k2!="acceptedBy"}},False,False),
     R("join bringing a suspended person","enterprise.join",{"acceptance":{**acc,"people":[acc["people"][0],{"person":pb,"binding":{**binding,"subject":"sub-2"},"standing":"suspended"}]}}),
     R("join that leaves out a person's standing is refused","enterprise.join",{"acceptance":{**acc,"people":[{"person":pa,"binding":binding}]}},False,False),
     R("publish without a policy field is refused","enterprise.publish",{"publication":{k2:v for k2,v in pub.items() if k2!="policy"}},False,False),
     R("publish with a member twice is refused","enterprise.publish",{"publication":{**pub,"members":[pa,pa,pb]}},False,False),
     R("publish with a need twice is refused","enterprise.publish",{"publication":{**pub,"needs":[{"kind":"person","person":pb},{"kind":"person","person":pb}]}},False,False),
     R("publish naming one team twice (the schema cannot say)","enterprise.publish",{"publication":{**pub,"teams":[{"group":"t1","name":"Design"},{"group":"t1","name":"Other"}]}},True,False),
     R("publish with a 2048-byte origin","enterprise.publish",{"publication":{**pub,"origin":"https://o1.example:"+"0"*(2048-23)+"8443"}}),
     R("publish with an origin over 2048 bytes is refused","enterprise.publish",{"publication":{**pub,"origin":"https://o1.example:"+"0"*(2049-23)+"8443"}},False,False),
     R("publish with an upper-case scheme","enterprise.publish",{"publication":{**pub,"origin":"HTTPS://o1.example"}}),
     A("admin invites an organization whose name holds a line separator",{"kind":"invite","organizationName":"A\u2028B","expiresAtMs":5000}),
     R("leave","enterprise.leave",{"organization":"o1"}),
     R("bind","enterprise.person.bind",{"binding":binding,"email":"Ada@Example.com","displayName":"Ada"}),
     R("bind without an email","enterprise.person.bind",{"binding":binding,"displayName":"Ada"}),
     R("bind with a null email is refused","enterprise.person.bind",{"binding":binding,"email":None,"displayName":"Ada"},False,False),
     R("bind with a name over 64 characters is refused","enterprise.person.bind",{"binding":binding,"displayName":"x"*65},False,False),
     R("bind with a 64-character name","enterprise.person.bind",{"binding":binding,"displayName":"\u00e9"*64}),
     R("publish with an 80-character team name","enterprise.publish",{"publication":{**pub,"teams":[{"group":"t1","name":"\u00e9"*80}]}}),
     R("publish with a team name over 80 characters is refused","enterprise.publish",{"publication":{**pub,"teams":[{"group":"t1","name":"x"*81}]}},False,False),
     R("offer to a person","enterprise.offer",{"subject":{"kind":"person","person":pa},"offerRevision":1}),
     R("offer to a team","enterprise.offer",{"subject":{"kind":"team","organization":"o2","group":"t2"},"offerRevision":2}),
     R("offer to an unknown kind is refused","enterprise.offer",{"subject":{"kind":"group","group":"t2"},"offerRevision":1},False,False),
     R("withdraw an offer","enterprise.withdrawOffer",{"subject":{"kind":"person","person":pa},"offerRevision":1}),
     R("a malformed person id is refused","enterprise.offer",{"subject":{"kind":"person","person":"pe_ABC"},"offerRevision":1},False,False),
     R("an unknown method is refused","enterprise.remove",{"organization":"o1"},False,False),
     R("an unknown parameter is refused","enterprise.leave",{"organization":"o1","now":True},False,False),
     R("an empty request id is refused","enterprise.leave",{"organization":"o1"},False,False,rid=""),
     A("admin invites",{"kind":"invite","organizationName":"Org Three","expiresAtMs":5000}),
     R("admin with an empty session is refused","enterprise.admin",{"session":"","expectedRevision":1,"change":{"kind":"suspend","person":pa}},False,False),
     R("admin with an 8 KiB session","enterprise.admin",{"session":"s"*8192,"expectedRevision":1,"change":{"kind":"suspend","person":pa}}),
     R("admin with a session over 8 KiB is refused","enterprise.admin",{"session":"s"*8193,"expectedRevision":1,"change":{"kind":"suspend","person":pa}},False,False),
     A("admin invite expiring past 2^53-1 is refused",{"kind":"invite","organizationName":"Org Three","expiresAtMs":9007199254740992},False,False),
     A("admin naming one admin twice is refused",{"kind":"setAdmins","admins":[pa,pa]},False,False),
     A("admin withdraws an invite",{"kind":"withdrawInvite","invite":iref1}),
     A("admin withdrawing a raw invite id is refused",{"kind":"withdrawInvite","invite":"i1"},False,False),
     A("admin removes an organization",{"kind":"removeOrg","organization":"o2"}),
     A("admin sets the default rule",{"kind":"setPolicy","policy":policy}),
     A("admin sets the sign-in source",{"kind":"setIdentity","identity":identity}),
     A("admin sets the admins",{"kind":"setAdmins","admins":[pa,pb]}),
     A("admin renames",{"kind":"rename","person":pa,"displayName":"Ada L"}),
     A("admin suspends",{"kind":"suspend","person":pa}),
     A("admin restores",{"kind":"restore","person":pa}),
     A("admin removes a person",{"kind":"remove","person":pa}),
     A("admin recovers an organization's admin",{"kind":"recoverAdmin","organization":"o1","person":pb}),
     A("admin with sixty-five admins is refused",{"kind":"setAdmins","admins":["pe_"+"a"*24+"abcdefghijklmnopqrstuvwxyz234567"[i//32]+"abcdefghijklmnopqrstuvwxyz234567"[i%32] for i in range(65)]},False,False),
     S("a signed view",{"id":"1","result":{"kind":"view","view":view,"signature":sig,"rotations":[]}}),
     S("a signed rich view",{"id":"1","result":{"kind":"view","view":rich,"signature":KNOWN_SIGNATURE,"rotations":[]}}),
     S("a view of a suspended person the provider has never listed",{"id":"1","result":{"kind":"view","view":{**view,"people":[{**view["people"][0],"standing":"suspended","awaitsListing":True}]},"signature":sig,"rotations":[]}}),
     S("a view of an active person who awaits a listing is refused (the schema cannot say)",{"id":"1","result":{"kind":"view","view":{**view,"people":[{**view["people"][0],"awaitsListing":True}]},"signature":sig,"rotations":[]}},True,False),
     S("a view that spells out awaiting no listing is refused",{"id":"1","result":{"kind":"view","view":{**view,"people":[{**view["people"][0],"standing":"suspended","awaitsListing":False}]},"signature":sig,"rotations":[]}},False,False),
     S("a signed view carrying two TLS roots",{"id":"1","result":{"kind":"view","view":{**view,"authorityTlsRoots":[k(9),k(10)]},"signature":sig,"rotations":[]}}),
     S("a view with no TLS root is refused",{"id":"1","result":{"kind":"view","view":{**view,"authorityTlsRoots":[]},"signature":sig,"rotations":[]}},False,False),
     S("a view with three TLS roots is refused",{"id":"1","result":{"kind":"view","view":{**view,"authorityTlsRoots":[k(9),k(10),k(11)]},"signature":sig,"rotations":[]}},False,False),
     S("a view with duplicate TLS roots is refused",{"id":"1","result":{"kind":"view","view":{**view,"authorityTlsRoots":[k(9),k(9)]},"signature":sig,"rotations":[]}},False,False),
     S("a signed view carrying a rotation",{"id":"1","result":{"kind":"view","view":view,"signature":sig,"rotations":[{"from":k(1),"to":k(3),"signature":sig}]}}),
     S("a view without its rotations is refused",{"id":"1","result":{"kind":"view","view":view,"signature":sig}},False,False),
     S("a view carrying nine rotations is refused",{"id":"1","result":{"kind":"view","view":view,"signature":sig,"rotations":[{"from":k(1),"to":k(3),"signature":sig}]*9}},False,False),
     S("a rotation naming several new keys is refused",{"id":"1","result":{"kind":"view","view":view,"signature":sig,"rotations":[{"from":k(1),"to":[k(3),k(4)],"signature":sig}]}},False,False),
     S("a rotation without the key it replaces is refused",{"id":"1","result":{"kind":"view","view":view,"signature":sig,"rotations":[{"to":k(3),"signature":sig}]}},False,False),
     S("not modified",{"id":"1","result":{"kind":"notModified"}}),
     S("not modified with an extra field is refused",{"id":"1","result":{"kind":"notModified","extra":1}},False,False),
     S("unchanged with an extra field is refused",{"id":"1","result":{"kind":"unchanged","extra":1}},False,False),
     S("a view without a recovery field is refused",{"id":"1","result":{"kind":"view","view":{k2:v for k2,v in view.items() if k2!="recovery"},"signature":sig,"rotations":[]}},False,False),
     S("a view of one that lists another organization is refused (the schema cannot say)",{"id":"1","result":{"kind":"view","view":{**view,"ofOne":True},"signature":sig,"rotations":[]}},True,False),
     S("a view of one listing only its own organization is read",{"id":"1","result":{"kind":"view","view":{**view,"ofOne":True,"orgs":view["orgs"][:1]},"signature":sig,"rotations":[]}}),
     S("a view issued past 2^53-1 is refused",{"id":"1","result":{"kind":"view","view":{**view,"issuedAtMs":9007199254740992},"signature":sig,"rotations":[]}},False,False),
     S("a view with a person bound seventeen times is refused",{"id":"1","result":{"kind":"view","view":{**view,"people":[{**view["people"][0],"bindings":[{**binding,"subject":f"sub-{i}"} for i in range(17)]}]},"signature":sig,"rotations":[]}},False,False),
     S("a view with a person bound twice the same way is refused",{"id":"1","result":{"kind":"view","view":{**view,"people":[{**view["people"][0],"bindings":[binding,binding]}]},"signature":sig,"rotations":[]}},False,False),
     S("a view listing one person twice with two standings (the schema cannot say)",{"id":"1","result":{"kind":"view","view":{**view,"people":[view["people"][0],{**view["people"][0],"standing":"removed"}]},"signature":sig,"rotations":[]}},True,False),
     S("a view repeating a membership row is refused",{"id":"1","result":{"kind":"view","view":{**view,"memberships":view["memberships"]*2},"signature":sig,"rotations":[]}},False,False),
     S("a view naming one organization twice (the schema cannot say)",{"id":"1","result":{"kind":"view","view":{**view,"orgs":[view["orgs"][0],{**view["orgs"][0],"name":"Other"}]},"signature":sig,"rotations":[]}},True,False),
     S("an error message over 1024 characters is refused",{"id":"1","error":{"code":"conflict","message":"x"*1025}},False,False),
     S("committed",{"id":"1","result":{"kind":"committed","revision":5}}),
     S("invited",{"id":"1","result":{"kind":"invited","revision":5,"invite":iref1,"token":token_str}}),
     S("invited with mismatched invite ref is refused (the schema cannot say)",{"id":"1","result":{"kind":"invited","revision":5,"invite":iref2,"token":token_str}},True,False),
     S("invited with a token over 4 KiB is refused",{"id":"1","result":{"kind":"invited","revision":5,"invite":iref1,"token":"a"*4097}},False,False),
     S("unchanged",{"id":"1","result":{"kind":"unchanged"}}),
     S("bound",{"id":"1","result":{"kind":"bound","person":pa,"revision":4}}),
     S("bound without a revision is refused",{"id":"1","result":{"kind":"bound","person":pa}},False,False),
     R("admin lists people","enterprise.admin.people",{"person":pa,"query":"alice","after":pb,"standing":"suspended"}),
     R("admin lists people with query over 256 bytes is refused","enterprise.admin.people",{"person":pa,"query":"a"*257},False,False),
     S("admin people page",{"id":"1","result":{"kind":"people","people":[{"person":pa,"name":"Alice","email":"alice@example.com","standing":"suspended","organizations":[{"organization":"o1","name":"Acme"}]}],"after":pa}}),
     S("admin people page with thirty-three rows is refused",{"id":"1","result":{"kind":"people","people":[{"person":pa,"name":"Alice","email":None,"standing":"active","organizations":[]}]*33,"after":None}},False,False),
     S("an unknown result kind is refused",{"id":"1","result":{"kind":"maybe"}},False,False),
     S("a response with both result and error is refused",{"id":"1","result":{"kind":"unchanged"},"error":{"code":"conflict","message":""}},False,False),
     S("an unknown error code is refused",{"id":"1","error":{"code":"teapot","message":"no"}},False,False),
     S("a view with an unknown standing is refused",{"id":"1","result":{"kind":"view","view":{**view,"people":[{**view["people"][0],"standing":"gone"}]},"signature":sig,"rotations":[]}},False,False),
    ]
    for code in codes:
        cases.append(S(f"error {code}",{"id":"1","error":{"code":code,"message":"refused"}}))
    def C(name,value):
        return {"name":name,"value":value,"canonical":canon(value)}
    signing=[
     C("a view",view),
     C("a rich view",rich),
     C("a rotation",{"from":k(1),"to":k(3)}),
     C("names, escapes and non-ASCII text",{"b":"line\nbreak \"quoted\" \\ tab\t","a":"\u00e9t\u00e9 \u65e5\u672c","c":[3,{"z":None,"y":True}]}),
     C("control, separator and astral characters",{"d":"\u0001\u001f\u007f\u2028\u2029 \U0001F600","e":"/"}),
    ]
    known={"case":"a rich view","seed":KNOWN_SEED,"domain":"nessa-enterprise-view/v1","public":KNOWN_PUBLIC,"signature":KNOWN_SIGNATURE}
    import hashlib
    digest=lambda text: b64(hashlib.sha256(text.encode("utf-8")).digest())
    claim0={"tag":"nessa-enterprise-caller/v1","channel":b64(bytes([1])*32),"audience":"https://authority.example","organization":"o1",
            "request":b64(bytes([2])*32),"issuedAtMs":1000,"nonce":b64(bytes([3])*16),"intent":b64(bytes([4])*32)}
    def P(name,**changes):
        value={**claim0,**changes}
        return {"name":name,"value":value,"canonical":canon(value),"claim":digest(canon(value))}
    caller=[
     P("an admin call"),
     P("a call with no intent",intent=None),
     P("another channel",channel=b64(bytes([5])*32)),
     P("another audience",audience="https://other.example"),
     P("another organization",organization="o2"),
     P("another request",request=b64(bytes([6])*32)),
     P("another issue time",issuedAtMs=1001),
     P("another nonce",nonce=b64(bytes([7])*16)),
     P("another intent",intent=b64(bytes([8])*32)),
    ]
    invite={"kind":"invite","organizationName":"Acme","expiresAtMs":5000}
    def I(name,enterprise="ent-e",audience="https://authority.example",change=invite,revision=7):
        body=canon({"tag":"nessa-enterprise-admin-intent/v1","enterprise":enterprise,"audience":audience,"change":change})
        raw=body.encode("utf-8")+revision.to_bytes(8,"big")
        return {"name":name,"enterprise":enterprise,"audience":audience,"change":change,"expectedRevision":revision,"canonical":body,"intent":b64(hashlib.sha256(raw).digest())}
    intents=[
     I("an invite at revision 7"),
     I("another enterprise",enterprise="ent-f"),
     I("another audience",audience="https://other.example"),
     I("another change",change={"kind":"suspend","person":pa}),
     I("another revision",revision=8),
    ]
    def D(name,frame):
        body=canon(frame)
        return {"name":name,"value":frame,"canonical":body,"request":b64(hashlib.sha256(body.encode("utf-8")).digest())}
    requests=[
     D("a view",{"id":"1","method":"enterprise.view","params":{"organization":"o1"}}),
     D("the same view under another id",{"id":"2","method":"enterprise.view","params":{"organization":"o1"}}),
     D("an admin change",{"id":"1","method":"enterprise.admin","params":{"session":"s","expectedRevision":3,"change":{"kind":"suspend","person":pa}}}),
     D("a publish with non-ASCII text",{"id":"1","method":"enterprise.publish","params":{"publication":{**pub,"teams":[{"group":"t1","name":"Zo\u00eb \u65e5\u672c"}]}}}),
    ]
    def T(name,enterprise="ent-e",invite_id="i1",view_key_byte=1,tls_root_byte=9):
        body={**token_body,"enterprise":enterprise,"invite":invite_id,"viewKey":k(view_key_byte),
              "authority":{"origin":"https://authority.example","tlsRootSha256":k(tls_root_byte)}}
        return {"name":name,"body":body,"canonical":canon(body),"token":encode_invite_token(body),
                "inviteRef":invite_ref(invite_id),
                "fingerprint":invite_fingerprint(enterprise,bytes([view_key_byte])*32,bytes([tls_root_byte])*32)}
    invite_tokens=[
     T("base invite token"),
     T("another view key",view_key_byte=2),
     T("another TLS root",tls_root_byte=10),
     T("another enterprise",enterprise="ent-f"),
    ]
    return {"version":1,"wire":cases,"signing":signing,"knownAnswer":known,"callerProofs":caller,"adminIntents":intents,"requestDigests":requests,"inviteTokens":invite_tokens}
