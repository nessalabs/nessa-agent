use super::{PlacementError, PlacementFeed, PlacementStore};
use crate::{
    apply, route, HostName, PlacementEpoch, PlacementSnapshot, RouteAddress, RouteDecision,
    RouteKey,
};
use futures_util::StreamExt;
use nessa_deployment_core::{CellId, DeploymentId, SlotId};
use std::time::Duration;

pub const CONTRACT_DOMAIN: &str = "cells.example";

pub async fn placement_contract(
    store: &dyn PlacementStore,
    feed: &dyn PlacementFeed,
) -> PlacementSnapshot {
    let eu = CellId::new("eu1").unwrap();
    let us = CellId::new("us1").unwrap();
    let a = SlotId::new("a").unwrap();
    let b = SlotId::new("b").unwrap();
    let acme = DeploymentId::new("acme").unwrap();
    let beta = DeploymentId::new("beta").unwrap();
    let address = |text: &str| RouteAddress::new(text).unwrap();
    let chat = HostName::new("chat.acme.com").unwrap();
    let key = [7u8; 32];
    let mut watched = feed.watch();
    let mut epochs: Vec<PlacementEpoch> = Vec::new();
    let mut moved = |epoch: PlacementEpoch| {
        assert!(
            epochs.last().is_none_or(|last| *last < epoch),
            "every change takes a higher epoch than every change before it"
        );
        epochs.push(epoch);
        epoch
    };

    assert_eq!(feed.snapshot().await.unwrap(), PlacementSnapshot::default());
    assert_eq!(
        feed.resolve(&RouteKey::Deployment(acme.clone()), PlacementEpoch::FIRST)
            .await,
        Err(PlacementError::NotFound),
        "an authority with no change yet has no epoch to answer with"
    );
    assert_eq!(
        store.place(&acme, &eu, None).await,
        Err(PlacementError::NotFound),
        "a deployment is placed only on a cell that has registered"
    );
    assert_eq!(
        store
            .replica(
                &eu,
                &a,
                &address("10.0.0.1:7443"),
                Some(PlacementEpoch::FIRST)
            )
            .await,
        Err(PlacementError::NotFound)
    );
    let first = moved(
        store
            .replica(&eu, &a, &address("10.0.0.1:7443"), None)
            .await
            .unwrap(),
    );
    assert_eq!(
        store
            .replica(&eu, &b, &address("10.0.0.2:7443"), None)
            .await,
        Err(PlacementError::Stale { epoch: first })
    );
    let second = moved(
        store
            .replica(&eu, &b, &address("10.0.0.2:7443"), Some(first))
            .await
            .unwrap(),
    );
    assert_eq!(
        store.set_weight(&eu, &a, 5, first).await,
        Err(PlacementError::Stale { epoch: second })
    );
    assert_eq!(
        store
            .set_weight(&eu, &SlotId::new("z").unwrap(), 5, second)
            .await,
        Err(PlacementError::NotFound)
    );
    assert_eq!(
        store.set_weight(&us, &a, 5, second).await,
        Err(PlacementError::NotFound)
    );
    let weighted = moved(store.set_weight(&eu, &a, 5, second).await.unwrap());
    let readdressed = moved(
        store
            .replica(&eu, &a, &address("10.0.0.9:7443"), Some(weighted))
            .await
            .unwrap(),
    );
    let cell = feed.snapshot().await.unwrap().cells[&eu].clone();
    assert_eq!(cell.epoch, readdressed);
    assert_eq!(
        cell.replicas
            .iter()
            .map(|one| (one.replica.as_str(), one.address.as_str(), one.weight))
            .collect::<Vec<_>>(),
        [("a", "10.0.0.9:7443", 5), ("b", "10.0.0.2:7443", 0)],
        "a replica keeps its weight when its address moves, and a new one starts at 0"
    );

    assert_eq!(
        store.place(&acme, &eu, Some(first)).await,
        Err(PlacementError::NotFound)
    );
    assert_eq!(
        store.remove(&acme, first).await,
        Err(PlacementError::NotFound)
    );
    assert_eq!(
        store.register_key(&acme, key).await,
        Err(PlacementError::NotFound)
    );
    assert_eq!(
        store.alias(&chat, &acme).await,
        Err(PlacementError::NotFound)
    );
    let placed = moved(store.place(&acme, &eu, None).await.unwrap());
    assert_eq!(
        store.place(&acme, &eu, None).await,
        Err(PlacementError::Stale { epoch: placed })
    );
    store.register_key(&acme, key).await.unwrap();
    assert!(
        feed.resolve(&RouteKey::Deployment(acme.clone()), placed.next().unwrap())
            .await
            .is_ok(),
        "a new binding is a change of its own, above the placement before it"
    );
    store.register_key(&acme, key).await.unwrap();
    for inside in ["cells.example", "beta.cells.example", "a.b.cells.example"] {
        assert_eq!(
            store.alias(&HostName::new(inside).unwrap(), &acme).await,
            Err(PlacementError::Taken),
            "{inside} is at or under the routing domain, where names are deployment ids"
        );
    }
    store.alias(&chat, &acme).await.unwrap();
    store.alias(&chat, &acme).await.unwrap();
    let beta_placed = moved(store.place(&beta, &eu, None).await.unwrap());
    assert_eq!(
        store.register_key(&beta, key).await,
        Err(PlacementError::Taken)
    );
    assert_eq!(store.alias(&chat, &beta).await, Err(PlacementError::Taken));

    let by_key = RouteKey::NativeKey(key);
    let by_alias = RouteKey::Host(chat.clone());
    let by_name = RouteKey::Deployment(acme.clone());
    let snapshot = feed.snapshot().await.unwrap();
    for route_key in [&by_key, &by_alias, &by_name] {
        for pick in 0..16 {
            assert_eq!(
                route(&snapshot, route_key, pick),
                RouteDecision::Forward {
                    cell: eu.clone(),
                    replica: a.clone(),
                },
                "a replica at weight 0 is never picked"
            );
        }
        let resolved = feed.resolve(route_key, placed).await.unwrap().unwrap();
        assert_eq!((&resolved.deployment, resolved.epoch), (&acme, placed));
    }
    assert_eq!(
        feed.resolve(&RouteKey::NativeKey([8; 32]), placed)
            .await
            .unwrap(),
        None
    );
    assert!(matches!(
        feed.resolve(&by_name, PlacementEpoch::new(beta_placed.get() + 1000).unwrap())
            .await,
        Err(PlacementError::Stale { epoch }) if epoch >= beta_placed
    ));

    assert_eq!(
        store.remove(&acme, first).await,
        Err(PlacementError::Stale { epoch: placed })
    );
    let gone = moved(store.remove(&acme, placed).await.unwrap());
    assert_eq!(
        store.remove(&acme, placed).await,
        Err(PlacementError::NotFound)
    );
    assert_eq!(feed.resolve(&by_alias, gone).await.unwrap(), None);
    assert_eq!(store.alias(&chat, &beta).await, Err(PlacementError::Taken));
    assert_eq!(
        store.register_key(&beta, key).await,
        Err(PlacementError::Taken),
        "a removed deployment's names and keys are never given to another"
    );
    assert_eq!(
        store.alias(&chat, &acme).await,
        Err(PlacementError::NotFound)
    );
    assert_eq!(
        store.place(&acme, &eu, None).await,
        Err(PlacementError::Stale { epoch: gone })
    );
    let third = moved(
        store
            .replica(&us, &a, &address("10.1.0.1:7443"), None)
            .await
            .unwrap(),
    );
    let back = moved(store.place(&acme, &us, Some(gone)).await.unwrap());
    let landed = feed.resolve(&by_name, back).await.unwrap().unwrap();
    assert_eq!(
        (&landed.cell, landed.epoch),
        (&us, back),
        "a reader that names the newest change gets it"
    );
    assert_eq!(
        feed.resolve(&by_name, back.next().unwrap()).await,
        Err(PlacementError::Stale { epoch: back })
    );
    let moved_beta = moved(store.place(&beta, &us, Some(beta_placed)).await.unwrap());
    assert!(third < back && back < moved_beta);

    let wide = CellId::new("wide").unwrap();
    let mut at = None;
    for index in 0..crate::MAX_CELL_REPLICAS {
        let slot = SlotId::new(format!("r{index}")).unwrap();
        at = Some(moved(
            store
                .replica(&wide, &slot, &address("10.2.0.1:7443"), at)
                .await
                .unwrap(),
        ));
    }
    assert_eq!(
        store
            .replica(
                &wide,
                &SlotId::new("one-more").unwrap(),
                &address("10.2.0.2:7443"),
                at
            )
            .await,
        Err(PlacementError::Full),
        "the authority never makes a cell that a reader would refuse"
    );
    moved(
        store
            .replica(
                &wide,
                &SlotId::new("r0").unwrap(),
                &address("10.2.0.3:7443"),
                at,
            )
            .await
            .unwrap(),
    );

    let last = feed.snapshot().await.unwrap();
    assert_eq!(last.deployments[&acme].cell, us);
    assert_eq!(last.deployments[&beta].epoch, moved_beta);
    assert!(last.removed.is_empty());
    assert_eq!(last.keys.len(), 2);
    assert_eq!(route(&last, &by_alias, 3), RouteDecision::NoReplica);

    let mut cache = PlacementSnapshot::default();
    while cache != last {
        let next = nessa_timer::clock::timeout(Duration::from_secs(10), watched.next())
            .await
            .expect("what the feed delivers leaves the authority's snapshot")
            .expect("the feed stays open");
        apply(&mut cache, next);
    }
    assert_eq!(
        cache, last,
        "a subscriber from before the first change converges on the snapshot"
    );
    last
}
