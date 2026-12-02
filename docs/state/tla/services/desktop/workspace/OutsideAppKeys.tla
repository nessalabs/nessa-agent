---- MODULE OutsideAppKeys ----
\* A key the person makes for a program outside Nessa, and that program.
\*
\* The gateway owns each key: none, active, revoked. Issue is idempotent by
\* request id, and only the first answer to a request carries the secret.
\* Settings owns its dialog and stamps every issue with the dialog's version:
\* an answer for a dialog closed or opened again since is dropped, and its key
\* stays listed. The outside program owns its connection and stamps every
\* connect with its own version: a handle that arrives for an older connect is
\* closed unread. A revoked key ends the program's session and the program
\* stops for good.
EXTENDS Naturals, FiniteSets

CONSTANTS Keys, Reqs, MaxVersion

None == "none"

VARIABLES
  key,        \* the gateway's keys: none, active, revoked
  madeBy,     \* which request made which key (None until it is made)
  secretOut,  \* how many answers have carried each key's secret
  shown,      \* how many times Settings showed each key's secret
  dialog,     \* Settings' dialog: phase, version, request, key
  answers,    \* issue answers on their way to Settings
  app,        \* the outside program: phase, version, key, handle
  handles,    \* connect answers on their way to the program
  sessions,   \* the gateway sessions open with each key
  readStale   \* the program read through a session that was not current

vars == <<key, madeBy, secretOut, shown, dialog, answers, app, handles,
          sessions, readStale>>

Phases == {"closed", "naming", "issuing", "showing"}
AppPhases == {"standalone", "connecting", "connected", "stopped"}
Versions == 0..MaxVersion

TypeOK ==
  /\ key \in [Keys -> {None, "active", "revoked"}]
  /\ madeBy \in [Reqs -> Keys \cup {None}]
  /\ secretOut \in [Keys -> 0..2] /\ shown \in [Keys -> 0..2]
  /\ dialog.phase \in Phases /\ dialog.version \in Versions
  /\ dialog.req \in Reqs \cup {None} /\ dialog.key \in Keys \cup {None}
  /\ answers \subseteq [version: Versions, key: Keys, secret: BOOLEAN]
  /\ app.phase \in AppPhases /\ app.version \in Versions
  /\ app.key \in Keys \cup {None} /\ app.handle \in Versions
  /\ handles \subseteq [version: Versions, key: Keys]
  /\ sessions \subseteq Keys
  /\ readStale \in BOOLEAN

Init ==
  /\ key = [k \in Keys |-> None]
  /\ madeBy = [r \in Reqs |-> None]
  /\ secretOut = [k \in Keys |-> 0] /\ shown = [k \in Keys |-> 0]
  /\ dialog = [phase |-> "closed", version |-> 0, req |-> None, key |-> None]
  /\ answers = {}
  /\ app = [phase |-> "standalone", version |-> 0, key |-> None, handle |-> 0]
  /\ handles = {}
  /\ sessions = {}
  /\ readStale = FALSE

AppVars == <<app, handles, sessions, readStale>>

\* ---- Settings' dialog ----

Open ==
  /\ dialog.phase = "closed" /\ dialog.version < MaxVersion
  /\ dialog' = [phase |-> "naming", version |-> dialog.version + 1,
                req |-> None, key |-> None]
  /\ UNCHANGED <<key, madeBy, secretOut, shown, answers>> /\ UNCHANGED AppVars

\* Make: a fresh request id, kept for retries of this one issue.
Make(r) ==
  /\ dialog.phase = "naming"
  /\ madeBy[r] = None
  /\ dialog' = [dialog EXCEPT !.phase = "issuing", !.req = r]
  /\ UNCHANGED <<key, madeBy, secretOut, shown, answers>> /\ UNCHANGED AppVars

Close ==
  /\ dialog.phase # "closed" /\ dialog.version < MaxVersion
  /\ dialog' = [phase |-> "closed", version |-> dialog.version + 1,
                req |-> None, key |-> None]
  /\ UNCHANGED <<key, madeBy, secretOut, shown, answers>> /\ UNCHANGED AppVars

\* ---- The gateway ----

\* The issue (or a retry of it) reaches the gateway. A request seen before
\* answers the same key with no secret.
Issue(k) ==
  /\ dialog.phase = "issuing" /\ dialog.req # None
  /\ LET r == dialog.req IN
     IF madeBy[r] = None
     THEN /\ key[k] = None
          /\ key' = [key EXCEPT ![k] = "active"]
          /\ madeBy' = [madeBy EXCEPT ![r] = k]
          /\ secretOut' = [secretOut EXCEPT ![k] = @ + 1]
          /\ answers' = answers \cup
               {[version |-> dialog.version, key |-> k, secret |-> TRUE]}
     ELSE /\ k = madeBy[r]
          /\ answers' = answers \cup
               {[version |-> dialog.version, key |-> k, secret |-> FALSE]}
          /\ UNCHANGED <<key, madeBy, secretOut>>
  /\ UNCHANGED <<shown, dialog>> /\ UNCHANGED AppVars

\* Revoke ends every session with the key; the program hears it and stops.
Revoke(k) ==
  /\ key[k] = "active"
  /\ key' = [key EXCEPT ![k] = "revoked"]
  /\ sessions' = sessions \ {k}
  /\ app' = IF app.key = k /\ app.phase \in {"connecting", "connected"}
            THEN [app EXCEPT !.phase = "stopped", !.handle = 0]
            ELSE app
  /\ UNCHANGED <<madeBy, secretOut, shown, dialog, answers, handles, readStale>>

\* ---- Settings hears an answer ----

Answer(a) ==
  /\ a \in answers
  /\ answers' = answers \ {a}
  /\ IF dialog.phase = "issuing" /\ dialog.version = a.version
     THEN /\ dialog' = [dialog EXCEPT !.phase = "showing", !.key = a.key]
          /\ shown' = IF a.secret THEN [shown EXCEPT ![a.key] = @ + 1] ELSE shown
     ELSE UNCHANGED <<dialog, shown>>
  /\ UNCHANGED <<key, madeBy, secretOut>> /\ UNCHANGED AppVars

\* ---- The outside program ----

Connect(k) ==
  /\ app.phase = "standalone" /\ app.version < MaxVersion
  /\ app' = [phase |-> "connecting", version |-> app.version + 1, key |-> k,
             handle |-> 0]
  /\ handles' = handles \cup {[version |-> app.version + 1, key |-> k]}
  /\ UNCHANGED <<key, madeBy, secretOut, shown, dialog, answers, sessions, readStale>>

\* The gateway answers a connect: a session for an active key, else refused.
Handle(h) ==
  /\ h \in handles
  /\ handles' = handles \ {h}
  /\ IF key[h.key] = "active"
        /\ app.phase = "connecting" /\ app.version = h.version
     THEN /\ app' = [app EXCEPT !.phase = "connected", !.handle = h.version]
          /\ sessions' = sessions \cup {h.key}
     ELSE /\ app' = IF key[h.key] = "revoked" /\ app.version = h.version
                       /\ app.phase = "connecting"
                    THEN [app EXCEPT !.phase = "stopped"]
                    ELSE app
          /\ UNCHANGED sessions
  /\ UNCHANGED <<key, madeBy, secretOut, shown, dialog, answers, readStale>>

\* The person turns the program's Nessa link off: it goes standalone, and a
\* connect still on its way is for an older version.
Disconnect ==
  /\ app.phase \in {"connecting", "connected"} /\ app.version < MaxVersion
  /\ sessions' = IF app.phase = "connected" THEN sessions \ {app.key} ELSE sessions
  /\ app' = [phase |-> "standalone", version |-> app.version + 1, key |-> None,
             handle |-> 0]
  /\ UNCHANGED <<key, madeBy, secretOut, shown, dialog, answers, handles, readStale>>

Read ==
  /\ app.phase = "connected"
  /\ readStale' = (readStale \/ app.handle # app.version
                     \/ app.key \notin sessions \/ key[app.key] # "active")
  /\ UNCHANGED <<key, madeBy, secretOut, shown, dialog, answers, app, handles, sessions>>

Next ==
  \/ Open \/ Close \/ \E r \in Reqs : Make(r)
  \/ \E k \in Keys : Issue(k) \/ Revoke(k) \/ Connect(k)
  \/ \E a \in answers : Answer(a)
  \/ \E h \in handles : Handle(h)
  \/ Disconnect \/ Read

Spec == Init /\ [][Next]_vars

\* ---- What must hold ----

SecretLeavesOnce == \A k \in Keys : secretOut[k] <= 1
SecretShownOnce == \A k \in Keys : shown[k] <= 1
ShowingIsThisRequest ==
  dialog.phase = "showing" => madeBy[dialog.req] = dialog.key
RevokedHasNoSession == \A k \in sessions : key[k] = "active"
NoStaleRead == ~readStale
ConnectedIsCurrent ==
  app.phase = "connected" =>
    /\ app.handle = app.version /\ app.key \in sessions /\ key[app.key] = "active"
StoppedStays == [][app.phase = "stopped" => app'.phase = "stopped"]_vars
====
