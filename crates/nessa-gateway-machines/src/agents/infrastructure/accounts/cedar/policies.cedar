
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

@id("agent-account.shared-default-admin")
permit (
    principal is NessaAgentAccount::Caller,
    action in [NessaAgentAccount::Action::"rename", NessaAgentAccount::Action::"signIn"],
    resource is NessaAgentAccount::Account
)
when { !(resource has owner) && principal.role == "admin" };
