//! Pure values for local gateway identity, address, and publication agreement.

mod value_objects;

pub use value_objects::{
    EndpointIdentity, GatewayEndpoint, GatewayEndpointAdvertisement, ListenRecord,
    ManagedRuntimeIdentity,
};
