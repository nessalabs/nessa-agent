---- MODULE AppProjectChats ----
\* The chats an installed app starts in the project made for it
\* (design/features/gateway/plugins.md, PLUGIN-003 and PLUGIN-011). The
\* person owns every chat in the project; the app may act on a chat only
\* because the chat's project was made for this install (the channel's
\* madeFor). Uninstall, under the app's gate, removes the project and the
\* chats in it; a reinstall is a new install with a new project. The gate
\* is abstracted to the one chat the app is acting on.
EXTENDS Naturals, FiniteSets

VARIABLES live, inst, chats, acting
vars == <<live, inst, chats, acting>>

MaxInstalls == 2
Installs == 1..MaxInstalls

\* The one rule that lets an app act on a chat it does not own: the chat's
\* project was made for this install.
MadeForThisInstall(c) == c = inst

Init == live = FALSE /\ inst = 1 /\ chats = {} /\ acting = 0

\* Setup reaches live: the project made for this install exists.
SetUp ==
    /\ ~live
    /\ live' = TRUE
    /\ UNCHANGED <<inst, chats, acting>>

\* The live app starts a chat in its own project. Each chat is named by
\* the install its project was made for; one chat a project is enough.
Start ==
    /\ live /\ inst \notin chats
    /\ chats' = chats \cup {inst}
    /\ UNCHANGED <<live, inst, acting>>

\* The app acts on a chat (send, steer, read) under its gate.
Act(c) ==
    /\ live /\ acting = 0 /\ c \in chats /\ MadeForThisInstall(c)
    /\ acting' = c
    /\ UNCHANGED <<live, inst, chats>>

\* The admitted act lands and lets the gate go.
Land ==
    /\ acting # 0
    /\ acting' = 0
    /\ UNCHANGED <<live, inst, chats>>

\* Uninstall takes the gate, then removes the project and its chats.
Uninstall ==
    /\ live /\ acting = 0
    /\ live' = FALSE /\ chats' = chats \ {inst}
    /\ UNCHANGED <<inst, acting>>

\* Installing again is a new install, which sets up its own project.
Reinstall ==
    /\ ~live /\ inst < MaxInstalls
    /\ inst' = inst + 1
    /\ UNCHANGED <<live, chats, acting>>

Next ==
    \/ SetUp \/ Start \/ Land \/ Uninstall \/ Reinstall
    \/ \E c \in Installs : Act(c)

Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ live \in BOOLEAN /\ inst \in Installs
    /\ chats \subseteq Installs /\ acting \in {0} \cup Installs

\* The app acts only on a chat in the project made for its live install.
AppActsOnlyInItsProject == acting # 0 => (live /\ acting = inst /\ acting \in chats)

\* No chat outlives the install its project was made for.
NoOrphanChats == chats \subseteq {inst}

\* After uninstall the app's project holds no chat.
UninstallLeavesNoChats == ~live => inst \notin chats
====
