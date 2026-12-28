@id("sandbox.reset")
permit (principal is NessaConversation::Person, action == NessaConversation::Action::"sandbox.reset", resource is NessaConversation::Conversation)
when { principal in resource.owner && principal.organization == resource.organization && !resource.deleted };

@id("sandbox.egress")
permit (principal is NessaConversation::Conversation, action == NessaConversation::Action::"sandbox.egress", resource is NessaConversation::EgressHost)
when { principal.organization == resource.organization && !principal.deleted && (resource.origin == "default" || resource.origin == "connector") };
