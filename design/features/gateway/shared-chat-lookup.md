# Shared chat lookup and viewer fanout

A local viewer opens a retained chat through the peer cache that holds it. The cache answers a specific conversation by its existing keyed catalogue row or grant row. Listing remains a bounded walk.

- **SHARED-LOOKUP-001** A retained open, history read or artifact membership check uses the exact saved receiver and conversation identity. Catalogue metadata comes from the existing row decoder, including purge and deletion fences. The caller must already be admitted through the existing read path. Required scenarios: `offline_catalogue_reads_saved_scope_and_bounded_pages`, `the_owner_reads_a_granted_chat_and_cannot_write_it` and `another_principal_is_not_told_the_granted_chat_exists`.
- **SHARED-LOOKUP-002** An indexed catalogue read decodes only the requested payload. The test also exercises a deletion marker and a different receiver. Required scenario: `offline_catalogue_reads_saved_scope_and_bounded_pages`.

The viewer rehearsal uses one actual browser viewer and up to 49 additional authenticated Product view subscriptions. It records primary browser paint, healthy wire delivery, view payload bytes, process CPU ticks, and projection-read trace counts. The shaped connection belongs to the single slow viewer on that profile.
