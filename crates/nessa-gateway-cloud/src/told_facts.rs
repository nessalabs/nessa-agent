use nessa_auth_ports::application::ports::Clock;

pub(crate) use nessa_telemetry::testing::told_in;

pub(crate) struct Stopped;
impl Clock for Stopped {
    fn unix_milliseconds(&self) -> u64 {
        1_766_466_000_000
    }
}
