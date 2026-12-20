---- MODULE AppSetupGrants ----
\* One installed app's setup, permission changes, version updates and team
\* block (design/features/gateway/plugins.md). It composes with
\* AppPrincipalGate (the gate a call holds) and AppPrincipalTeardown (the
\* end), abstracted here to one holder flag and one End step. Setup is a
\* saga of recorded steps whose effects are found again by id; a permission
\* change or an approved update bumps the install generation under the gate,
\* which stands for revoking the app credential and issuing a new one; a
\* call carries the generation it was sent under and is admitted only if
\* that is the current one. Bytes load only when the digest on disk is the
\* approved one. One call slot, two digests.
EXTENDS Naturals, TLC

VARIABLES step, gen, granted, trust, approved, disk, running,
          pending, pendWide, pendTrust, pc, sentGen, admGen, holder,
          projects, convs, ended, lastBy, lastWide, lastTrust
vars == <<step, gen, granted, trust, approved, disk, running,
          pending, pendWide, pendTrust, pc, sentGen, admGen, holder,
          projects, convs, ended, lastBy, lastWide, lastTrust>>

MaxGen == 1
Digests == {"d1", "d2"}
\* The recorded setup steps: the row, the app's project, the app's own
\* conversation, then live.
StepRow == 1
StepProject == 2
StepOwn == 3
StepLive == 4
Live == step = StepLive

Init ==
    /\ step = 0 /\ gen = 0 /\ granted = TRUE
    /\ trust \in {"nessa", "team", "local"}
    /\ approved = "d1" /\ disk = "d1" /\ running = "none"
    /\ pending = "none" /\ pendWide = FALSE /\ pendTrust = "none"
    /\ pc = "idle" /\ sentGen = 0 /\ admGen = 0 /\ holder = FALSE
    /\ projects = 0 /\ convs = 0 /\ ended = FALSE
    /\ lastBy = "setup" /\ lastWide = FALSE /\ lastTrust = "none"

\* One setup step after the person approved "d1" on the setup sheet. A
\* blocked app is never set up. The project and the conversation have ids
\* derived from the install, so the step that makes one finds it when it
\* runs again.
SetupStep ==
    /\ step < StepLive /\ ~ended /\ trust # "blocked"
    /\ step' = step + 1
    /\ projects' = IF step + 1 = StepProject /\ projects = 0 THEN 1 ELSE projects
    /\ convs' = IF step + 1 = StepOwn /\ convs = 0 THEN 1 ELSE convs
    /\ UNCHANGED <<gen, granted, trust, approved, disk, running, pending, pendWide, pendTrust, pc, sentGen, admGen, holder, ended, lastBy, lastWide, lastTrust>>

\* A crash after a step and its resume: the recorded step runs again and
\* finds its own effect by id.
Redo ==
    /\ step \in {StepProject, StepOwn} /\ ~ended
    /\ projects' = IF step = StepProject /\ projects = 0 THEN 1 ELSE projects
    /\ convs' = IF step = StepOwn /\ convs = 0 THEN 1 ELSE convs
    /\ UNCHANGED <<step, gen, granted, trust, approved, disk, running, pending, pendWide, pendTrust, pc, sentGen, admGen, holder, ended, lastBy, lastWide, lastTrust>>

\* The page loads only when the bytes on disk have the approved digest.
Load ==
    /\ Live /\ ~ended /\ running = "none" /\ disk = approved
    /\ running' = disk
    /\ UNCHANGED <<step, gen, granted, trust, approved, disk, pending, pendWide, pendTrust, pc, sentGen, admGen, holder, projects, convs, ended, lastBy, lastWide, lastTrust>>

\* Something on the computer swaps the app's files.
Tamper ==
    /\ ~ended /\ disk = approved /\ disk' \in Digests \ {disk}
    /\ UNCHANGED <<step, gen, granted, trust, approved, running, pending, pendWide, pendTrust, pc, sentGen, admGen, holder, projects, convs, ended, lastBy, lastWide, lastTrust>>

\* The running page sends a plugins.call with the credential it holds.
Send ==
    /\ pc = "idle" /\ running # "none" /\ ~ended
    /\ pc' = "sent" /\ sentGen' = gen
    /\ UNCHANGED <<step, gen, granted, trust, approved, disk, running, pending, pendWide, pendTrust, admGen, holder, projects, convs, ended, lastBy, lastWide, lastTrust>>

\* Cedar admits it under the gate when the app is installed, the current
\* generation grants the permission, and the credential's generation is
\* the current one.
Admit ==
    /\ pc = "sent" /\ ~holder /\ ~ended /\ granted /\ sentGen = gen
    /\ pc' = "admitted" /\ admGen' = sentGen /\ holder' = TRUE
    /\ UNCHANGED <<step, gen, granted, trust, approved, disk, running, pending, pendWide, pendTrust, sentGen, projects, convs, ended, lastBy, lastWide, lastTrust>>

\* Otherwise it is refused.
Refuse ==
    /\ pc = "sent" /\ (ended \/ ~granted \/ sentGen # gen)
    /\ pc' = "idle"
    /\ UNCHANGED <<step, gen, granted, trust, approved, disk, running, pending, pendWide, pendTrust, sentGen, admGen, holder, projects, convs, ended, lastBy, lastWide, lastTrust>>

\* The admitted call lands, or fails, and lets the gate go.
Land ==
    /\ pc = "admitted"
    /\ pc' = "idle" /\ holder' = FALSE
    /\ UNCHANGED <<step, gen, granted, trust, approved, disk, running, pending, pendWide, pendTrust, sentGen, admGen, projects, convs, ended, lastBy, lastWide, lastTrust>>

\* The owner turns a permission off or on from the app's settings. Under
\* the gate, so calls admitted before have landed; the generation moves and
\* the credential is reissued at it.
GrantChange ==
    /\ Live /\ ~ended /\ ~holder /\ gen < MaxGen
    /\ granted' = ~granted /\ gen' = gen + 1
    /\ UNCHANGED <<step, trust, approved, disk, running, pending, pendWide, pendTrust, pc, sentGen, admGen, holder, projects, convs, ended, lastBy, lastWide, lastTrust>>

\* A new version arrives asking for the same permissions or more, made by
\* Nessa, approved by the team, or neither (a local version). It
\* waits; the old bytes keep running. A Nessa or team version whose
\* signature check fails is refused, which is Decline.
UpdateArrives(d, w, t) ==
    /\ Live /\ ~ended /\ pending = "none" /\ d # approved
    /\ t \in IF trust = "local" THEN {"local"} ELSE {trust, "local"}
    /\ pending' = d /\ pendWide' = w /\ pendTrust' = t
    /\ UNCHANGED <<step, gen, granted, trust, approved, disk, running, pc, sentGen, admGen, holder, projects, convs, ended, lastBy, lastWide, lastTrust>>

\* The person approves it on the update sheet, or, for an app made by
\* Nessa or approved by the team that asks for no new permission, its
\* signature check passes. Under the gate the new bytes are written and approved,
\* the page reloads, and the credential is reissued.
Approve(byPerson) ==
    /\ pending # "none" /\ ~ended /\ ~holder /\ gen < MaxGen
    /\ byPerson \/ (pendTrust \in {"nessa", "team"} /\ ~pendWide)
    /\ approved' = pending /\ disk' = pending /\ running' = "none"
    /\ pending' = "none" /\ pendWide' = FALSE /\ pendTrust' = "none"
    /\ gen' = gen + 1
    /\ lastBy' = (IF byPerson THEN "person" ELSE "check")
    \* Only what a check alone approved is kept for the invariants.
    /\ lastWide' = (~byPerson /\ pendWide)
    /\ lastTrust' = (IF byPerson THEN "none" ELSE pendTrust)
    /\ UNCHANGED <<step, granted, trust, pc, sentGen, admGen, holder, projects, convs, ended>>

\* The person declines it: the old bytes keep running.
Decline ==
    /\ pending # "none"
    /\ pending' = "none" /\ pendWide' = FALSE /\ pendTrust' = "none"
    /\ UNCHANGED <<step, gen, granted, trust, approved, disk, running, pc, sentGen, admGen, holder, projects, convs, ended, lastBy, lastWide, lastTrust>>

\* Uninstall, as AppPrincipalTeardown ends it: under the gate, then nothing
\* runs and the project and conversation go.
End ==
    /\ ~ended /\ ~holder
    /\ ended' = TRUE /\ running' = "none" /\ projects' = 0 /\ convs' = 0
    /\ pending' = "none"
    /\ UNCHANGED <<step, gen, granted, trust, approved, disk, pendWide, pendTrust, pc, sentGen, admGen, holder, lastBy, lastWide, lastTrust>>

\* The team blocks the app's source while it is installed: it is ended the
\* same way, under the gate.
Block ==
    /\ trust # "blocked" /\ ~holder
    /\ trust' = "blocked" /\ ended' = TRUE /\ running' = "none"
    /\ projects' = 0 /\ convs' = 0 /\ pending' = "none"
    /\ UNCHANGED <<step, gen, granted, approved, disk, pendWide, pendTrust, pc, sentGen, admGen, holder, lastBy, lastWide, lastTrust>>

Next ==
    \/ SetupStep \/ Redo \/ Load \/ Tamper \/ Send \/ Admit \/ Refuse \/ Land
    \/ GrantChange \/ Decline \/ End \/ Block
    \/ \E b \in BOOLEAN : Approve(b)
    \/ \E d \in Digests, w \in BOOLEAN, t \in {"nessa", "team", "local"} : UpdateArrives(d, w, t)

Spec == Init /\ [][Next]_vars /\ WF_vars(SetupStep)

TypeOK ==
    /\ step \in 0..StepLive /\ gen \in 0..MaxGen     /\ projects \in 0..2 /\ convs \in 0..2
    /\ pc \in {"idle", "sent", "admitted"} /\ running \in Digests \cup {"none"}

\* Nothing of the app runs or is admitted before setup is live.
SetupNeverHalfMade == ~Live => (running = "none" /\ pc = "idle")

\* Only bytes whose digest was approved ever run.
ApprovedBytesOnly == running \in {"none", approved}

\* A call in flight was admitted under the generation in force now, and
\* that generation grants it.
AdmittedUnderCurrentGrant == pc = "admitted" => (admGen = gen /\ granted)

\* A retried setup never makes a second project or conversation.
OneProject == projects <= 1 /\ convs <= 1

\* A live app has its project and its first conversation.
LiveHasItsPlace == (Live /\ ~ended) => (projects = 1 /\ convs = 1)

\* A version installs on its check alone only if Nessa made it or the team
\* approved that version; a local app's always asks the person.
LocalUpdateAskedPerson ==
    /\ lastBy = "check" => lastTrust \in {"nessa", "team"}
    /\ trust = "local" => lastBy # "check"

\* No version asking for more permissions installed on its check alone.
NoSilentWidening == ~lastWide

\* After uninstall nothing runs and nothing of the app is left.
UninstallLeavesNothing ==
    ended => (running = "none" /\ projects = 0 /\ convs = 0 /\ pc # "admitted")

\* A blocked app runs nothing and has nothing set up.
BlockedLeavesNothing ==
    trust = "blocked" => (running = "none" /\ projects = 0 /\ convs = 0 /\ pc # "admitted")

\* A setup that was started and not ended reaches live.
SetupFinishes == (step > 0 /\ trust # "blocked") ~> (Live \/ ended)
====
