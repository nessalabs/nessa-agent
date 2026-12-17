---- MODULE LocalTabTitle ----
\* Two panel tabs, each on its own conversation. The gateway keeps one title
\* per conversation: its first message titles it, conversation.rename (the
\* desktop window's chat row) replaces it, and a later message never does.
\* A panel tab rename stays in this window; an unedited tab follows the
\* gateway's title.
EXTENDS Naturals, FiniteSets
Tabs == {"A", "B"}
VARIABLES title, edited, chosen, gw, listed, last, before, gwBefore, target
vars == <<title, edited, chosen, gw, listed, last, before, gwBefore, target>>
Init ==
  /\ title = [tab \in Tabs |-> "none"]
  /\ edited = {}
  /\ chosen = [tab \in Tabs |-> "none"]
  /\ gw = [tab \in Tabs |-> "none"]
  /\ listed = [tab \in Tabs |-> FALSE]
  /\ last = "init"
  /\ before = title
  /\ gwBefore = gw
  /\ target = "A"
Step(tab, kind) ==
  /\ target' = tab /\ last' = kind /\ before' = title /\ gwBefore' = gw
\* The panel's Rename: a nonblank trimmed name, kept in this window only.
Rename == \E tab \in Tabs:
  /\ Step(tab, "rename")
  /\ title' = [title EXCEPT ![tab] = "local"]
  /\ chosen' = [chosen EXCEPT ![tab] = "local"]
  /\ edited' = edited \cup {tab}
  /\ UNCHANGED <<gw, listed>>
RefuseEmpty == \E tab \in Tabs:
  /\ Step(tab, "empty")
  /\ UNCHANGED <<title, edited, chosen, gw, listed>>
\* A person's message: titles a conversation that has no title, else nothing.
Message == \E tab \in Tabs:
  /\ Step(tab, "message")
  /\ gw' = [gw EXCEPT ![tab] = IF @ = "none" THEN "first" ELSE @]
  /\ listed' = [listed EXCEPT ![tab] = TRUE]
  /\ UNCHANGED <<title, edited, chosen>>
\* An agent's ask or reply lists a conversation but never titles it; it
\* matters only before the conversation is listed.
AgentSpeaks == \E tab \in Tabs:
  /\ ~listed[tab]
  /\ Step(tab, "agent")
  /\ listed' = [listed EXCEPT ![tab] = TRUE]
  /\ UNCHANGED <<title, edited, chosen, gw>>
\* conversation.rename from another surface; a conversation nothing was said
\* in is listed nowhere and is left so.
RemoteRename == \E tab \in Tabs:
  /\ listed[tab]
  /\ Step(tab, "remote")
  /\ gw' = [gw EXCEPT ![tab] = "renamed"]
  /\ UNCHANGED <<title, edited, chosen, listed>>
\* A replacement view reaches the tab with the gateway's title.
Project == \E tab \in Tabs:
  /\ Step(tab, "project")
  /\ title' = [title EXCEPT ![tab] =
       IF tab \in edited \/ gw[tab] = "none" THEN @ ELSE gw[tab]]
  /\ UNCHANGED <<edited, chosen, gw, listed>>
Next == Rename \/ RefuseEmpty \/ Message \/ AgentSpeaks \/ RemoteRename \/ Project
Spec == Init /\ [][Next]_vars

EditedTitleRetained == \A tab \in edited: title[tab] = chosen[tab]
OtherTabUnchanged == last = "rename" => \A tab \in Tabs \ {target}: title[tab] = before[tab]
EmptyNoRename == last = "empty" => title = before
LocalRenameStaysLocal == last = "rename" => gw = gwBefore
MessageKeepsTitle ==
  (last = "message" /\ gwBefore[target] # "none") => gw[target] = gwBefore[target]
DerivedFollowsGateway ==
  (last = "project" /\ target \notin edited /\ gw[target] # "none")
    => title[target] = gw[target]
====
