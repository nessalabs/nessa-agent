use super::*;

fn test_connection() -> Connection {
    let connection = Connection::open_in_memory().unwrap();
    connection.execute_batch(DEFINITION).unwrap();
    connection
}

fn person_owner(org: &str, id: &str) -> Owner {
    Owner::person(
        OrganizationId::new(org).unwrap(),
        PrincipalId::new(id).unwrap(),
    )
}

fn insert_owner_head(connection: &Connection, owner: &Owner, head: i64) {
    let [org, kind, owner_id] = owned_by(owner);
    connection
        .execute(
            "INSERT INTO catalogue_owners (organization_id, owner_kind, owner_id, head)
             VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT (organization_id, owner_kind, owner_id) DO UPDATE SET head = excluded.head",
            params![org, kind, owner_id, head],
        )
        .unwrap();
}

fn insert_conversation(connection: &Connection, owner: &Owner, id: &str, revision: i64) {
    let [org, kind, owner_id] = owned_by(owner);
    connection
        .execute(
            "INSERT INTO conversations (
                 id, organization_id, owner_kind, owner_id,
                 creator_surface, creator_id, creation_action, creation_requested_at_ms,
                 agent, model, approval_mode, creation_revision, change_revision,
                 creation_owner_kind, creation_owner_id
             ) VALUES (?1, ?2, ?3, ?4, 'desktop', 'alice', 'create', 1, 'claude', 'sonnet', 'ask', ?5, ?5, ?3, ?4)",
            params![id, org, kind, owner_id, revision],
        )
        .unwrap();
}

fn insert_departure(connection: &Connection, owner: &Owner, id: &str, revision: i64) {
    let [org, kind, owner_id] = owned_by(owner);
    connection
        .execute(
            "INSERT INTO owner_transfers (
                 conversation_id, organization_id, from_kind, from_id,
                 to_kind, to_id, initiator_id, surface, action, at_ms, departure_revision
             ) VALUES (?1, ?2, ?3, ?4, 'person', 'bob', 'alice', 'desktop', 'transfer', 1, ?5)",
            params![id, org, kind, owner_id, revision],
        )
        .unwrap();
}

#[test]
fn owner_head_matches_across_empty_conversations_departures_and_owners() {
    let connection = test_connection();
    let alice = person_owner("org", "alice");
    let bob = person_owner("org", "bob");

    assert_eq!(owner_head(&connection, &alice).unwrap(), 0);

    insert_owner_head(&connection, &alice, 3);
    insert_conversation(&connection, &alice, "c-1", 1);
    insert_conversation(&connection, &alice, "c-3", 3);
    assert_eq!(owner_head(&connection, &alice).unwrap(), 3);
    assert_eq!(owner_head(&connection, &bob).unwrap(), 0);

    insert_owner_head(&connection, &bob, 9);
    insert_departure(&connection, &bob, "c-dep-9", 9);
    assert_eq!(owner_head(&connection, &bob).unwrap(), 9);
    assert_eq!(owner_head(&connection, &alice).unwrap(), 3);

    insert_departure(&connection, &alice, "c-dep-2", 2);
    assert_eq!(owner_head(&connection, &alice).unwrap(), 3);

    insert_departure(&connection, &alice, "c-dep-3", 3);
    assert_eq!(owner_head(&connection, &alice).unwrap(), 3);

    insert_owner_head(&connection, &alice, 5);
    insert_departure(&connection, &alice, "c-dep-5", 5);
    assert_eq!(owner_head(&connection, &alice).unwrap(), 5);
}

#[test]
fn owner_head_uses_indexed_maxima_within_vm_step_budget() {
    let connection = test_connection();
    let alice = person_owner("org", "alice");
    let total_conversations = 500_i64;
    let total_departures = 50_i64;
    let highest = total_conversations + total_departures;

    insert_owner_head(&connection, &alice, highest);
    for revision in 1..=total_conversations {
        insert_conversation(&connection, &alice, &format!("c-{revision}"), revision);
    }
    for offset in 1..=total_departures {
        let revision = total_conversations + offset;
        insert_departure(&connection, &alice, &format!("d-{revision}"), revision);
    }

    assert_eq!(owner_head(&connection, &alice).unwrap(), highest);

    let mut statement = connection.prepare(OWNER_HEAD_LATEST_SQL).unwrap();
    let latest: Option<i64> = statement
        .query_row(owned_by(&alice), |row| row.get(0))
        .unwrap();
    assert_eq!(latest, Some(highest));

    let vm_steps = statement.get_status(rusqlite::StatementStatus::VmStep);
    assert!(
        vm_steps < 100,
        "expected indexed maxima to stay under 100 VM steps, got {vm_steps}"
    );
}
