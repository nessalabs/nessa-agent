//! Adapters for the Cloud Box ports.
mod box_homes;
mod websocket_probe;
pub use box_homes::bind_box_homes;
pub use websocket_probe::WebSocketGatewayProbe;
