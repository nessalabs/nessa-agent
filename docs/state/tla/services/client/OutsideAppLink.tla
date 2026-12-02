---- MODULE OutsideAppLink ----
\* A program outside Nessa, linked to the gateway with one key.
\*
\* The gateway owns the key: active until revoked, and a revoke ends every
\* session it opened. The program owns its link and stamps every connect with
\* its version: a handle that arrives for an older connect is closed unread.
\* Once the key is revoked the program stops for good. The key itself is made
\* in Settings: OutsideAppKeys.tla.
EXTENDS Naturals

CONSTANTS MaxVersion

VARIABLES
  key,        \* the gateway's key: active or revoked
  app,        \* the program: phase, version, the version its handle is for
  handles,    \* connect answers on their way to the program, by version
  session,    \* the gateway holds a session open for the key
  readStale,  \* the program read through a session that was not current
  stoppedOnce \* the program has stopped at some point

vars == <<key, app, handles, session, readStale, stoppedOnce>>

Phases == {"standalone", "connecting", "connected", "stopped"}

TypeOK ==
  /\ key \in {"active", "revoked"}
  /\ app.phase \in Phases /\ app.version \in 0..MaxVersion
  /\ app.handle \in 0..MaxVersion
  /\ handles \subseteq 1..MaxVersion
  /\ session \in BOOLEAN /\ readStale \in BOOLEAN /\ stoppedOnce \in BOOLEAN

Init ==
  /\ key = "active"
  /\ app = [phase |-> "standalone", version |-> 0, handle |-> 0]
  /\ handles = {}
  /\ session = FALSE
  /\ readStale = FALSE
  /\ stoppedOnce = FALSE

Connect ==
  /\ app.phase = "standalone" /\ app.version < MaxVersion
  /\ app' = [phase |-> "connecting", version |-> app.version + 1, handle |-> 0]
  /\ handles' = handles \cup {app.version + 1}
  /\ UNCHANGED <<key, session, readStale>>

\* The gateway answers a connect: a session for an active key, else refused.
Handle(h) ==
  /\ handles' = handles \ {h}
  /\ IF key = "active" /\ app.phase = "connecting" /\ app.version = h
     THEN /\ app' = [app EXCEPT !.phase = "connected", !.handle = h]
          /\ session' = TRUE
     ELSE /\ app' = IF key = "revoked" /\ app.phase = "connecting" /\ app.version = h
                    THEN [app EXCEPT !.phase = "stopped"]
                    ELSE app
          /\ UNCHANGED session
  /\ UNCHANGED <<key, readStale>>

\* The person turns the link off: a connect still on its way is now older.
Disconnect ==
  /\ app.phase \in {"connecting", "connected"} /\ app.version < MaxVersion
  /\ session' = FALSE
  /\ app' = [phase |-> "standalone", version |-> app.version + 1, handle |-> 0]
  /\ UNCHANGED <<key, handles, readStale>>

\* Revoke ends the key's session; the program hears credential_revoked.
Revoke ==
  /\ key = "active"
  /\ key' = "revoked"
  /\ session' = FALSE
  /\ app' = IF app.phase \in {"connecting", "connected"}
            THEN [app EXCEPT !.phase = "stopped", !.handle = 0]
            ELSE app
  /\ UNCHANGED <<handles, readStale>>

Read ==
  /\ app.phase = "connected"
  /\ readStale' = (readStale \/ app.handle # app.version \/ ~session
                     \/ key # "active")
  /\ UNCHANGED <<key, app, handles, session>>

Next ==
  /\ \/ Connect \/ Disconnect \/ Revoke \/ Read
     \/ \E h \in handles : Handle(h)
  /\ stoppedOnce' = (stoppedOnce \/ app'.phase = "stopped")

Spec == Init /\ [][Next]_vars

RevokedHasNoSession == session => key = "active"
NoStaleRead == ~readStale
ConnectedIsCurrent ==
  app.phase = "connected" =>
    /\ app.handle = app.version /\ session /\ key = "active"
StoppedStays == stoppedOnce => app.phase = "stopped"
====
