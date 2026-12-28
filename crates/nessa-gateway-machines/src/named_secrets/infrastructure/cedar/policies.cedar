@id("named-secret.own-chat-it-was-given-to")
permit (
    principal is NessaNamedSecret::Person,
    action == NessaNamedSecret::Action::"use",
    resource is NessaNamedSecret::Secret
)
when { resource.owner == principal && resource.givenTo.contains(context.session) };
