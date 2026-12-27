@id("guest_call.methods")
permit (
    principal is NessaGuest::Guest,
    action == NessaGuest::Action::"call",
    resource is NessaGuest::Method
)
when { principal.active && resource.guest };
