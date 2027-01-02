use std::sync::{atomic::Ordering, Arc};

use crate::domain::{Ask, SimulatorId};

use super::{
    requests::Request,
    simulators::{unless_stopped, Phone, Simulators},
    Change, HelperFailure, PowerEnd, Repair, SimulatorError,
};

impl Simulators {
    pub async fn repair(
        self: &Arc<Self>,
        request: Request,
        id: SimulatorId,
    ) -> Result<(), SimulatorError> {
        let (all, asker) = (self.clone(), request.clone());
        let asked = format!("repair {id}");
        let work = async move {
            let phone = all.phone(&id);
            let mut taken = phone.turn().await?;
            let done = async {
                let is_on = all.is_on(&id).await;
                if is_on == Err(SimulatorError::Off) {
                    phone.is_anew();
                }
                is_on?;
                if !phone.is_half_repaired.load(Ordering::Relaxed) {
                    let is_off = all.apple.touch_is_off(&id).await?;
                    let open = all.answers(&id, &phone, is_off);
                    match unless_stopped(&mut taken.stops, false, open).await {
                        Err(SimulatorError::TouchOff { .. }) if is_off => {}
                        answered => return answered,
                    }
                }
                let mut change = Repair {
                    simulator: id.clone(),
                    end: None,
                    request: asker,
                };
                if !all.is_kept(Change::Repair(change.clone())).await {
                    return Err(SimulatorError::failed(
                        "the record of who asked could not be written, so nothing was repaired",
                    ));
                }
                phone.is_half_repaired.store(true, Ordering::Relaxed);
                let work = all.apple.repair_touch(&id);
                let repaired = unless_stopped(&mut taken.stops, true, work).await;
                phone
                    .is_half_repaired
                    .store(repaired.is_err(), Ordering::Relaxed);
                *phone.helper.lock().await = None;
                let repaired = match repaired {
                    Ok(()) => {
                        let seen = all.touch_stayed_on(&id).await;
                        seen.map_err(SimulatorError::after_a_change)
                    }
                    failed => failed,
                };
                change.end = Some(match &repaired {
                    Ok(()) => PowerEnd::Done,
                    Err(error) => PowerEnd::Failed(error.clone()),
                });
                let end_is_kept = all.is_kept(Change::Repair(change)).await;
                repaired?;
                if !end_is_kept {
                    return Err(SimulatorError::perhaps(
                        "it was repaired, and the record of it could not be written",
                    ));
                }
                let open = all.answers(&id, &phone, false);
                let open = unless_stopped(&mut taken.stops, true, open).await;
                open.map_err(SimulatorError::after_a_change)
            }
            .await;
            all.told(&id, phone, done)
        };
        self.requests.once(request, &asked, work).await
    }

    async fn touch_stayed_on(&self, id: &SimulatorId) -> Result<(), SimulatorError> {
        match self.apple.touch_is_off(id).await? {
            true => Err(SimulatorError::TouchOff { perhaps_done: true }),
            false => Ok(()),
        }
    }

    async fn answers(
        &self,
        id: &SimulatorId,
        phone: &Phone,
        touch_is_off: bool,
    ) -> Result<(), SimulatorError> {
        let ask = Ask::Ready { touch_is_off };
        let mut held = phone.helper.lock().await;
        if !touch_is_off && phone.has_refused_touch.swap(false, Ordering::Relaxed) {
            *held = None;
        }
        if let Some(kept) = held.as_mut() {
            match kept.helper.ask(&ask).await {
                Ok(_) => return Ok(()),
                Err(HelperFailure::TouchOff { perhaps_done }) => {
                    return Err(SimulatorError::TouchOff { perhaps_done })
                }
                Err(_) => *held = None,
            }
        }
        let done = self.held(id, &mut held).await?.helper.ask(&ask).await;
        self.kept_if_well(id, &mut held, done).await.map(drop)
    }
}
