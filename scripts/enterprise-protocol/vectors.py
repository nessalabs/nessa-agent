def build(codes):
    import base64
    k=lambda b: base64.urlsafe_b64encode(bytes([b])*32).decode().rstrip("=")
    sig=base64.urlsafe_b64encode(bytes([7])*64).decode().rstrip("=")
    pa="pe_"+"a"*26; pb="pe_"+"b"*26
    policy={"directory":"listed","sharingOut":"on","sharingIn":"off"}
    binding={"issuer":"https://sign-in.example","client":"nessa","subject":"sub-1"}
    identity={"issuer":"https://sign-in.example","client":"nessa","membership":"tokenClaim"}
    pub={"organization":"o1","revision":2,"policy":policy,"members":[pa,pb],"admins":[pa],"teams":[{"group":"t1","name":"Design"}],
         "teamMembers":[{"group":"t1","members":[pb]}],"needs":[{"kind":"person","person":pb},{"kind":"team","organization":"o2","group":"t2"}],"keys":[k(1)],"origin":"https://o1.example"}
    acc={"invite":"i1","enterprise":"ent-e","organization":"o1","currentEnterprise":"solo-o1","keys":[k(1),k(2)],"origin":None,"people":[{"person":pa,"binding":binding}],"proof":sig}
    def R(name,method,params,schema=True,decoder=True,rid="1"):
        return {"name":name,"def":"Request","value":{"id":rid,"method":method,"params":params},"schema":schema,"decoder":decoder}
    def A(name,change,schema=True,decoder=True):
        return R(name,"enterprise.admin",{"session":"s","expectedRevision":3,"change":change},schema,decoder)
    view={"enterprise":"ent-e","organization":"o1","revision":4,"issuedAtMs":1000,"maxAgeMs":600000,"identity":identity,"policy":policy,
     "orgs":[{"organization":"o1","name":"One","keys":[k(1)],"origin":None,"state":"joined","effectivePolicy":policy},
             {"organization":"o2","name":"Two","keys":[k(2)],"origin":"https://o2.example","state":"leaving","effectivePolicy":policy}],
     "people":[{"id":pa,"bindings":[binding],"email":"a@example.com","displayName":"Ada","standing":"active","changedAt":2}],
     "memberships":[{"person":pa,"organization":"o1"}],"teams":[{"organization":"o1","group":"t1","name":"Design"}],
     "teamMembers":[{"organization":"o2","group":"t2","members":[pa]}],
     "offers":[{"resourceOrg":"o2","subject":{"kind":"person","person":pa},"offerRevision":1}],
     "recovery":{"organization":"o1","person":pa,"atRevision":3,"requestedBy":pb}}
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
     R("join with a short proof is refused","enterprise.join",{"acceptance":{**acc,"proof":sig[:40]}},False,False),
     R("join with the same key twice is refused","enterprise.join",{"acceptance":{**acc,"keys":[k(1),k(1)]}},False,False),
     R("join listing one person twice is refused","enterprise.join",{"acceptance":{**acc,"people":[acc["people"][0],acc["people"][0]]}},False,False),
     R("join listing one person under two bindings (the schema cannot say)","enterprise.join",{"acceptance":{**acc,"people":[acc["people"][0],{"person":pa,"binding":{**binding,"subject":"sub-2"}}]}},True,False),
     R("join without an origin field is refused","enterprise.join",{"acceptance":{k2:v for k2,v in acc.items() if k2!="origin"}},False,False),
     R("publish without a policy field is refused","enterprise.publish",{"publication":{k2:v for k2,v in pub.items() if k2!="policy"}},False,False),
     R("publish with a member twice is refused","enterprise.publish",{"publication":{**pub,"members":[pa,pa,pb]}},False,False),
     R("publish with a need twice is refused","enterprise.publish",{"publication":{**pub,"needs":[{"kind":"person","person":pb},{"kind":"person","person":pb}]}},False,False),
     R("publish naming one team twice (the schema cannot say)","enterprise.publish",{"publication":{**pub,"teams":[{"group":"t1","name":"Design"},{"group":"t1","name":"Other"}]}},True,False),
     R("publish with a 2048-byte origin","enterprise.publish",{"publication":{**pub,"origin":"https://o1.example:"+"0"*(2048-23)+"8443"}}),
     R("publish with an origin over 2048 bytes is refused","enterprise.publish",{"publication":{**pub,"origin":"https://o1.example:"+"0"*(2049-23)+"8443"}},False,False),
     R("publish with an upper-case scheme","enterprise.publish",{"publication":{**pub,"origin":"HTTPS://o1.example"}}),
     A("admin invites an organization whose name holds a line separator",{"kind":"invite","organizationName":"A\u2028B","expiresAtMs":5000}),
     R("leave","enterprise.leave",{"organization":"o1"}),
     R("leave carrying the organization's membership","enterprise.leave",{"organization":"o1","publication":pub}),
     R("leave carrying another organization's publication (the schema cannot say)","enterprise.leave",{"organization":"o2","publication":pub},True,False),
     R("leave with a null publication is refused","enterprise.leave",{"organization":"o1","publication":None},False,False),
     R("leave carrying a publication with a member twice is refused","enterprise.leave",{"organization":"o1","publication":{**pub,"members":[pa,pa,pb]}},False,False),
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
     A("admin invite expiring past 2^53-1 is refused",{"kind":"invite","organizationName":"Org Three","expiresAtMs":9007199254740992},False,False),
     A("admin naming one admin twice is refused",{"kind":"setAdmins","admins":[pa,pa]},False,False),
     A("admin withdraws an invite",{"kind":"withdrawInvite","invite":"i1"}),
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
     S("a signed view",{"id":"1","result":{"kind":"view","view":view,"signature":sig}}),
     S("not modified",{"id":"1","result":{"kind":"notModified"}}),
     S("not modified with an extra field is refused",{"id":"1","result":{"kind":"notModified","extra":1}},False,False),
     S("unchanged with an extra field is refused",{"id":"1","result":{"kind":"unchanged","extra":1}},False,False),
     S("a view without a recovery field is refused",{"id":"1","result":{"kind":"view","view":{k2:v for k2,v in view.items() if k2!="recovery"},"signature":sig}},False,False),
     S("a view issued past 2^53-1 is refused",{"id":"1","result":{"kind":"view","view":{**view,"issuedAtMs":9007199254740992},"signature":sig}},False,False),
     S("a view with a person bound seventeen times is refused",{"id":"1","result":{"kind":"view","view":{**view,"people":[{**view["people"][0],"bindings":[{**binding,"subject":f"sub-{i}"} for i in range(17)]}]},"signature":sig}},False,False),
     S("a view with a person bound twice the same way is refused",{"id":"1","result":{"kind":"view","view":{**view,"people":[{**view["people"][0],"bindings":[binding,binding]}]},"signature":sig}},False,False),
     S("a view listing one person twice with two standings (the schema cannot say)",{"id":"1","result":{"kind":"view","view":{**view,"people":[view["people"][0],{**view["people"][0],"standing":"removed"}]},"signature":sig}},True,False),
     S("a view repeating a membership row is refused",{"id":"1","result":{"kind":"view","view":{**view,"memberships":view["memberships"]*2},"signature":sig}},False,False),
     S("a view naming one organization twice (the schema cannot say)",{"id":"1","result":{"kind":"view","view":{**view,"orgs":[view["orgs"][0],{**view["orgs"][0],"name":"Other"}]},"signature":sig}},True,False),
     S("an error message over 1024 characters is refused",{"id":"1","error":{"code":"conflict","message":"x"*1025}},False,False),
     S("committed",{"id":"1","result":{"kind":"committed","revision":5}}),
     S("unchanged",{"id":"1","result":{"kind":"unchanged"}}),
     S("bound",{"id":"1","result":{"kind":"bound","person":pa}}),
     S("an unknown result kind is refused",{"id":"1","result":{"kind":"maybe"}},False,False),
     S("a response with both result and error is refused",{"id":"1","result":{"kind":"unchanged"},"error":{"code":"conflict","message":""}},False,False),
     S("an unknown error code is refused",{"id":"1","error":{"code":"teapot","message":"no"}},False,False),
     S("a view with an unknown standing is refused",{"id":"1","result":{"kind":"view","view":{**view,"people":[{**view["people"][0],"standing":"gone"}]},"signature":sig}},False,False),
    ]
    for code in codes:
        cases.append(S(f"error {code}",{"id":"1","error":{"code":code,"message":"refused"}}))
    return {"version":1,"wire":cases}
