// Who may see, rename, choose, sign in and remove an agent account. The owner and the role
// are facts; the account with no owner is the agent's shared default.
// The store's queries hand this policy only default and the caller's own
// rows (registry.rs owned_row, visible): a rule that widens what a person
// may reach needs those queries widened too.

@id("agent-account.inactive")
forbid (principal is NessaAgentAccount::Caller, action, resource is NessaAgentAccount::Account)
when { !principal.active };

@id("agent-account.own")
permit (
    principal is NessaAgentAccount::Caller,
    action in [
        NessaAgentAccount::Action::"add",
        NessaAgentAccount::Action::"see",
        NessaAgentAccount::Action::"rename",
        NessaAgentAccount::Action::"choose",
        NessaAgentAccount::Action::"signIn",
        NessaAgentAccount::Action::"remove"
    ],
    resource is NessaAgentAccount::Account
)
when { resource has owner && resource.owner == principal };

@id("agent-account.shared-default")
permit (
    principal is NessaAgentAccount::Caller,
    action in [NessaAgentAccount::Action::"see", NessaAgentAccount::Action::"choose"],
    resource is NessaAgentAccount::Account
)
when { !(resource has owner) };

@id("agent-account.shared-default-rename")
permit (
    principal is NessaAgentAccount::Caller,
    action in [NessaAgentAccount::Action::"rename", NessaAgentAccount::Action::"signIn"],
    resource is NessaAgentAccount::Account
)
when { !(resource has owner) && principal.role == "admin" };
