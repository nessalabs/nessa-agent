--------------------------- MODULE DirectoryGrant ---------------------------
EXTENDS TLC
VARIABLES grant, ever, sink, pending, kind, phase, approver, within, held,
          decision, audit, effect, turn
vars == <<grant, ever, sink, pending, kind, phase, approver, within, held,
          decision, audit, effect, turn>>

\* One remote subject (a paired peer's receiver) and one tool call at a time.
\* grant is the laptop store's row for that subject: None (never held one),
\* Live, or Revoked. A revoked subject keeps its row, so it stays constrained.
\* held is the subject's read guard: a decision and its effect run under it,
\* and share or revoke take the write guard, so neither lands between them.
\* No host enforces an exec sandbox yet, so the exec boundary is never true.
Boundary == FALSE
\* Anyone shown a remote write's review may answer it; Cedar counts only an
\* allow from the laptop's owner.
PeerMayAnswer == TRUE
\* turn is the subject's running turn: None, on a harness that asks before
\* every command (Kept), or on one that runs commands unasked (Unkept).
Kinds == {"Read", "Write", "Native", "Exec"}

Init == /\ grant = "None" /\ ever = FALSE /\ sink = "Up" /\ pending = FALSE
        /\ kind = "None" /\ phase = "Idle" /\ approver = "none"
        /\ within = TRUE /\ held = FALSE /\ decision = "None"
        /\ audit = "None" /\ effect = [what |-> "None"] /\ turn = "None"

\* A share also stops a turn whose harness cannot keep the grant. It runs
\* under that conversation's submission lock, so a turn being admitted lands
\* first and is stopped with it.
Share == /\ ~held /\ grant # "Live" /\ grant' = "Live" /\ ever' = TRUE
         /\ turn' = IF turn = "Unkept" THEN "None" ELSE turn
         /\ UNCHANGED <<sink, pending, kind, phase, approver, within, held,
                        decision, audit, effect>>
Revoke == /\ ~held /\ grant = "Live" /\ grant' = "Revoked"
          /\ UNCHANGED <<ever, sink, pending, kind, phase, approver, within,
                         held, decision, audit, effect, turn>>

SinkDown == /\ sink' = "Down"
            /\ UNCHANGED <<grant, ever, pending, kind, phase, approver, within,
                           held, decision, audit, effect, turn>>
SinkUp == /\ sink' = "Up"
          /\ UNCHANGED <<grant, ever, pending, kind, phase, approver, within,
                         held, decision, audit, effect, turn>>
\* A decision record that could not be written is kept and written later.
Flush == /\ pending /\ sink = "Up" /\ pending' = FALSE
         /\ UNCHANGED <<grant, ever, sink, kind, phase, approver, within, held,
                        decision, audit, effect, turn>>

\* An asked call of a Kept turn starts, one at a time (an Unkept turn's asked
\* calls are decided the same way, and are not repeated here). A Nessa directory
\* write asks the owner first, unlocked.
\* What the last call left is cleared here, so idle states do not multiply.
Start(k) == /\ phase = "Idle" /\ turn = "Kept" /\ kind' = k /\ approver' = "none"
            /\ within' = TRUE /\ decision' = "None" /\ audit' = "None"
            /\ phase' = IF k = "Write" THEN "Asking" ELSE "Ready"
            /\ effect' = [what |-> "None"]
            /\ UNCHANGED <<grant, ever, sink, pending, held, turn>>
OwnerAllows == /\ phase = "Asking" /\ approver' = "owner" /\ phase' = "Ready"
               /\ UNCHANGED <<grant, ever, sink, pending, kind, within, held,
                              decision, audit, effect, turn>>
PeerAllows == /\ phase = "Asking" /\ PeerMayAnswer
              /\ approver' = "peer" /\ phase' = "Ready"
              /\ UNCHANGED <<grant, ever, sink, pending, kind, within, held,
                             decision, audit, effect, turn>>
\* Denied, expired, or withdrawn: the call is refused before any decision.
NoAnswer == /\ phase = "Asking" /\ phase' = "Idle"
            /\ UNCHANGED <<grant, ever, sink, pending, kind, approver, within,
                           held, decision, audit, effect, turn>>

\* Cedar's answer on the stored facts. An unconstrained subject's native
\* tools are not this gate's; its directory tools have nothing to open.
Cedar == CASE grant = "None" -> kind \in {"Native", "Exec"}
           [] grant = "Revoked" -> FALSE
           [] OTHER -> CASE kind = "Read" -> within
                         [] kind = "Write" -> within /\ approver = "owner"
                         [] kind = "Exec" -> within /\ Boundary
                         [] OTHER -> FALSE

\* decide_and_audit: take the read guard, ask Cedar, write the record. A
\* record the sink could not take is kept, and the call is refused.
Decide == /\ phase = "Ready" /\ ~held /\ held' = TRUE
          /\ IF sink = "Up"
               THEN /\ audit' = "Recorded" /\ decision' = IF Cedar THEN "Allow" ELSE "Deny"
                    /\ UNCHANGED pending
               ELSE /\ audit' = "Pending" /\ decision' = "Deny" /\ pending' = TRUE
          /\ phase' = "Decided"
          /\ UNCHANGED <<grant, ever, sink, kind, approver, within, effect, turn>>

\* The path can be swapped for a symlink, or a folder on it moved out, at
\* any moment; a path that starts outside is one swapped before the walk.
Swap == /\ within /\ within' = FALSE
        /\ UNCHANGED <<grant, ever, sink, pending, kind, phase, approver, held,
                       decision, audit, effect, turn>>

\* The open goes through the held directory handle, no-follow: a component
\* swapped since the walk is refused there, and that refusal is decided and
\* recorded too.
Act == /\ phase = "Decided" /\ decision = "Allow" /\ held
       /\ IF within \/ kind \in {"Native", "Exec"}
            THEN effect' = [what |-> kind, grant |-> grant, audit |-> audit,
                            approver |-> approver, within |-> within]
            ELSE UNCHANGED effect
       /\ pending' = (pending \/ (~within /\ kind \in {"Read", "Write"} /\ sink = "Down"))
       /\ held' = FALSE /\ phase' = "Idle"
       /\ UNCHANGED <<grant, ever, sink, kind, approver, within, decision, audit, turn>>
Refuse == /\ phase = "Decided" /\ decision = "Deny" /\ held
          /\ held' = FALSE /\ phase' = "Idle"
          /\ UNCHANGED <<grant, ever, sink, pending, kind, approver, within,
                         decision, audit, effect, turn>>

\* A turn is admitted only on a harness that keeps a folder grant once the
\* subject holds or held one.
Admit(h) == /\ phase = "Idle" /\ turn = "None" /\ (grant = "None" \/ h = "Kept") /\ turn' = h
            /\ effect' = [what |-> "None"]
            /\ UNCHANGED <<grant, ever, sink, pending, kind, phase, approver,
                           within, held, decision, audit>>
\* An unkept harness runs a command without asking: outside this gate.
Unasked == /\ phase = "Idle" /\ turn = "Unkept" /\ effect' = [what |-> "Unasked", grant |-> grant]
           /\ UNCHANGED <<grant, ever, sink, pending, kind, phase, approver,
                          within, held, decision, audit, turn>>
EndTurn == /\ phase = "Idle" /\ turn # "None" /\ turn' = "None"
           /\ effect' = [what |-> "None"] /\ kind' = "None" /\ approver' = "none"
           /\ within' = TRUE /\ decision' = "None" /\ audit' = "None"
           /\ UNCHANGED <<grant, ever, sink, pending, phase, held>>

Next == Share \/ Revoke \/ SinkDown \/ SinkUp \/ Flush
        \/ (\E h \in {"Kept", "Unkept"} : Admit(h)) \/ Unasked \/ EndTurn
        \/ (\E k \in Kinds : Start(k)) \/ OwnerAllows \/ PeerAllows \/ NoAnswer
        \/ Decide \/ Swap \/ Act \/ Refuse
Spec == Init /\ [][Next]_vars

TypeOK == /\ grant \in {"None", "Live", "Revoked"}
          /\ phase \in {"Idle", "Asking", "Ready", "Decided"}
          /\ decision \in {"None", "Allow", "Deny"}
          /\ audit \in {"None", "Recorded", "Pending"}
          /\ turn \in {"None", "Kept", "Unkept"}
\* Once a subject held a directory grant, it is never treated as one that
\* never did.
RevokedStaysConstrained == ever => grant # "None"
\* Every effect was allowed by a decision that was recorded first.
EffectRecorded == effect.what \notin {"None", "Unasked"} => effect.audit = "Recorded"
\* A directory read or write happens only under a live grant.
FileEffectUnderLiveGrant == effect.what \in {"Read", "Write"} => effect.grant = "Live"
\* A remote write happens only after the laptop's owner allowed it.
WriteApprovedByOwner == effect.what = "Write" => effect.approver = "owner"
\* What is read or written is inside the directory when it is opened.
EffectInside == effect.what \in {"Read", "Write"} => effect.within
\* A constrained subject never runs a command or a native harness tool.
NoExecOrNativeWhenConstrained ==
    effect.what \in {"Exec", "Native"} => effect.grant = "None"
\* No command runs unasked while the subject holds or held a grant.
NoUnaskedWhenConstrained == effect.what = "Unasked" => effect.grant = "None"
=============================================================================
