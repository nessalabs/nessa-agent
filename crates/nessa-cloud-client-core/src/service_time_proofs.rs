use crate::ServiceTime;

#[kani::proof]
fn proof_cloudcall_003_the_time_learned_is_the_services_own() {
    let service_ms: u64 = kani::any();
    let device_ms: u64 = kani::any();
    let later_ms: u64 = kani::any();
    kani::assume(service_ms <= i64::MAX as u64 && device_ms <= i64::MAX as u64);
    kani::assume(later_ms <= i64::MAX as u64 - service_ms.max(device_ms));
    let time = ServiceTime::learned(service_ms, device_ms);
    assert!(time.at(device_ms + later_ms) == service_ms + later_ms);
    assert!(ServiceTime::from_ahead_ms(time.ahead_ms()) == time);
    assert!(ServiceTime::default().at(device_ms) == device_ms);
    kani::cover!(service_ms > device_ms);
    kani::cover!(service_ms < device_ms);
}
