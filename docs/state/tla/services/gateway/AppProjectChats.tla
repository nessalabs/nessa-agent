---- MODULE AppProjectChats ----
\* The chats an installed app starts in the project made for it
\* (design/features/gateway/plugins.md, PLUGIN-016 and PLUGIN-011). The
\* person owns every chat in the project; the app may act on a chat only
\* because the chat's project was made for this install (the chat's
\* madeFor, copied from its project). Chat 0 is a chat in another project
\* of the person's, which no app was made for and which outlives every
\* install. Uninstall, under the app's gate, removes the project and the
\* chats in it and retires the install; a reinstall is a new install with a
\* new project. The gate is abstracted to the one chat the app acts on.
EXTENDS Integers, FiniteSets

VARIABLES live, inst, retired, chats, acting
vars == <<live, inst, retired, chats, acting>>

MaxInstalls == 2
Installs == 1..MaxInstalls
OtherProjectChat == 0
Chats == {OtherProjectChat} \cup Installs
NotActing == -1

\* The one rule that lets an app act on a chat it does not own: the chat's
\* project was made for this install.
MadeForThisInstall(c) == c = inst

Init ==
    /\ live = FALSE /\ inst = 1 /\ retired = {}
    /\ chats = {OtherProjectChat} /\ acting = NotActing

\* Setup reaches live: the project made for this install exists. An
\* uninstalled install never comes back; only a new one sets up.
SetUp ==
    /\ ~live /\ inst \notin retired
    /\ live' = TRUE
    /\ UNCHANGED <<inst, retired, chats, acting>>

\* The live app starts a chat in its own project. Each chat is named by
\* the install its project was made for; one chat a project is enough.
Start ==
    /\ live /\ inst \notin chats
    /\ chats' = chats \cup {inst}
    /\ UNCHANGED <<live, inst, retired, acting>>

\* The app acts on a chat (send, steer, read) under its gate.
Act(c) ==
    /\ live /\ acting = NotActing /\ c \in chats /\ MadeForThisInstall(c)
    /\ acting' = c
    /\ UNCHANGED <<live, inst, retired, chats>>

\* The admitted act lands and lets the gate go.
Land ==
    /\ acting # NotActing
    /\ acting' = NotActing
    /\ UNCHANGED <<live, inst, retired, chats>>

\* Uninstall takes the gate, then removes the project and its chats and
\* retires the install.
Uninstall ==
    /\ live /\ acting = NotActing
    /\ live' = FALSE /\ chats' = chats \ {inst}
    /\ retired' = retired \cup {inst}
    /\ UNCHANGED <<inst, acting>>

\* Installing again is a new install, which sets up its own project.
Reinstall ==
    /\ ~live /\ inst \in retired /\ inst < MaxInstalls
    /\ inst' = inst + 1
    /\ UNCHANGED <<live, retired, chats, acting>>

Next ==
    \/ SetUp \/ Start \/ Land \/ Uninstall \/ Reinstall
    \/ \E c \in Chats : Act(c)

Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ live \in BOOLEAN /\ inst \in Installs /\ retired \subseteq Installs
    /\ chats \subseteq Chats /\ acting \in {NotActing} \cup Chats

\* The app acts only on a chat in the project made for its live install.
AppActsOnlyInItsProject ==
    acting # NotActing => (live /\ acting = inst /\ acting \in chats)

\* No chat outlives the install its project was made for.
NoOrphanChats == chats \ {OtherProjectChat} \subseteq {inst}

\* After uninstall the app's project holds no chat.
UninstallLeavesNoChats == ~live => inst \notin chats

\* Uninstall touches no chat outside the app's project.
OtherProjectsKept == OtherProjectChat \in chats

\* An uninstalled install is never live again.
RetiredNeverLive == live => inst \notin retired
====
