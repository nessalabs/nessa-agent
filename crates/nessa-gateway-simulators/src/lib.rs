#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]

use std::{sync::Arc, time::Duration};

use async_trait::async_trait;
use base64::{engine::general_purpose::STANDARD as BASE64, Engine};
use futures_util::future::BoxFuture;
use nessa_contract_machines::limits::{
    MAX_SIMULATOR_DRAG_MS, MAX_SIMULATOR_KEYS, MAX_SIMULATOR_TEXT_BYTES,
};
use nessa_contract_machines::methods::{
    SimulatorsCancelInstall, SimulatorsCancelInstallError, SimulatorsDrag, SimulatorsDragError,
    SimulatorsFold, SimulatorsFoldError, SimulatorsGetLook, SimulatorsGetLookError,
    SimulatorsGetPicture, SimulatorsGetPictureError, SimulatorsGetScreen, SimulatorsGetScreenError,
    SimulatorsInstall, SimulatorsInstallError, SimulatorsList, SimulatorsListError,
    SimulatorsPress, SimulatorsPressError, SimulatorsRepair, SimulatorsRepairError,
    SimulatorsSetLook, SimulatorsSetLookError, SimulatorsStart, SimulatorsStartError,
    SimulatorsStop, SimulatorsStopError, SimulatorsTap, SimulatorsTapError, SimulatorsTouch,
    SimulatorsTouchError, SimulatorsTurn, SimulatorsTurnError, SimulatorsType, SimulatorsTypeError,
    SimulatorsWatch, SimulatorsWatchError,
};
use nessa_contract_machines::shapes::{
    LiveFeed, SimulatorAppearance, SimulatorButton, SimulatorDragParams, SimulatorFoldParams,
    SimulatorLook, SimulatorOrientation, SimulatorParams, SimulatorPicture, SimulatorPowerParams,
    SimulatorPressParams, SimulatorScreen, SimulatorSetLookParams, SimulatorSpot,
    SimulatorTapParams, SimulatorTextSize, SimulatorTouchParams, SimulatorTurnParams,
    SimulatorTypeParams, Simulators as Listed, SimulatorsCancelInstallParams,
    SimulatorsInstallParams, SimulatorsPart,
};
use nessa_gateway_frame::{Caller, Feeds, Handle, LiveSource, Refused, Routes, TooManyFeeds};
use nessa_product_values::{shapes::EmptyResult, NoParams, SharedRefusal, MAX_REQUEST_ID_BYTES};
use nessa_protocol::protocol::LISTED_ROOM_BYTES;
use nessa_simulators::{
    application::{Request, Simulators, Watched},
    domain::{Appearance, Ask, Button, Look, Orientation, Part, SimulatorId, Spot, TextSize, FLAT},
};

mod audit;
mod refusals;
mod told;

pub use audit::DurableSimulatorAudit;
use refusals::{Failed, Odd};

const USUAL_DRAG: Duration = Duration::from_millis(300);
const MOST_PICTURE_BYTES: usize = LISTED_ROOM_BYTES / 4 * 3;
const WHOLE: u64 = 10_000;

pub struct SimulatorsArea {
    pub simulators: Arc<Simulators>,
    pub feeds: Arc<Feeds>,
}

impl SimulatorsArea {
    pub fn routes(self) -> Routes {
        let area = Arc::new(self);
        Routes::new()
            .on::<SimulatorsList, _>(&area)
            .on::<SimulatorsGetScreen, _>(&area)
            .on::<SimulatorsGetPicture, _>(&area)
            .on::<SimulatorsWatch, _>(&area)
            .on::<SimulatorsStart, _>(&area)
            .on::<SimulatorsStop, _>(&area)
            .on::<SimulatorsTap, _>(&area)
            .on::<SimulatorsDrag, _>(&area)
            .on::<SimulatorsTouch, _>(&area)
            .on::<SimulatorsFold, _>(&area)
            .on::<SimulatorsTurn, _>(&area)
            .on::<SimulatorsGetLook, _>(&area)
            .on::<SimulatorsSetLook, _>(&area)
            .on::<SimulatorsType, _>(&area)
            .on::<SimulatorsPress, _>(&area)
            .on::<SimulatorsRepair, _>(&area)
            .on::<SimulatorsInstall, _>(&area)
            .on::<SimulatorsCancelInstall, _>(&area)
    }

    async fn input<E>(
        &self,
        request: Request,
        simulator: &str,
        ask: Ask,
    ) -> Result<EmptyResult, Refused<E>>
    where
        Refused<E>: From<Odd> + From<Failed>,
    {
        self.simulators
            .act(request, id(simulator)?, ask)
            .await
            .map_err(Failed)?;
        Ok(EmptyResult {})
    }
}

fn id(text: &str) -> Result<SimulatorId, Odd> {
    SimulatorId::parse(text).ok_or(Odd)
}

fn request(caller: &Caller, id: String) -> Result<Request, Odd> {
    if !(1..=MAX_REQUEST_ID_BYTES).contains(&id.len()) {
        return Err(Odd);
    }
    let by = caller.principal().as_str().to_owned();
    Ok(Request { id, by })
}

fn spot(SimulatorSpot { x, y }: SimulatorSpot) -> Result<Spot, Odd> {
    let part = |length: u64| length as f64 / WHOLE as f64;
    Spot::new(part(x), part(y)).ok_or(Odd)
}

#[async_trait]
impl Handle<SimulatorsList> for SimulatorsArea {
    async fn handle(
        &self,
        _: &Caller,
        _: NoParams,
    ) -> Result<Listed, Refused<SimulatorsListError>> {
        Ok(told::simulators(
            self.simulators.list().await.map_err(Failed)?,
        ))
    }
}

#[async_trait]
impl Handle<SimulatorsGetScreen> for SimulatorsArea {
    async fn handle(
        &self,
        _: &Caller,
        params: SimulatorParams,
    ) -> Result<SimulatorScreen, Refused<SimulatorsGetScreenError>> {
        let simulator = id(&params.simulator_id)?;
        let elements = self.simulators.screen(&simulator).await.map_err(Failed)?;
        Ok(told::screen(elements))
    }
}

#[async_trait]
impl Handle<SimulatorsGetPicture> for SimulatorsArea {
    async fn handle(
        &self,
        _: &Caller,
        params: SimulatorParams,
    ) -> Result<SimulatorPicture, Refused<SimulatorsGetPictureError>> {
        let simulator = id(&params.simulator_id)?;
        let picture = self.simulators.picture(&simulator, MOST_PICTURE_BYTES);
        Ok(SimulatorPicture {
            media_type: "image/jpeg".to_owned(),
            data: BASE64.encode(picture.await.map_err(Failed)?),
        })
    }
}

struct Picture(Watched);

#[async_trait]
impl LiveSource for Picture {
    async fn next(&mut self) -> Option<Vec<u8>> {
        self.0.next().await
    }

    fn stopped(&self) -> BoxFuture<'static, ()> {
        Box::pin(self.0.stopped())
    }
}

#[async_trait]
impl Handle<SimulatorsWatch> for SimulatorsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: SimulatorParams,
    ) -> Result<LiveFeed, Refused<SimulatorsWatchError>> {
        let simulator = id(&params.simulator_id)?;
        let place = self.feeds.place::<SimulatorsWatch>(caller.standing());
        let place = place.map_err(|TooManyFeeds| Refused::Shared(SharedRefusal::Busy))?;
        let watched = self.simulators.watch(&simulator).await.map_err(Failed)?;
        let ticket = self.feeds.open(place, Box::new(Picture(watched)));
        Ok(LiveFeed {
            ticket: ticket.to_string(),
        })
    }
}

#[async_trait]
impl Handle<SimulatorsStart> for SimulatorsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: SimulatorPowerParams,
    ) -> Result<EmptyResult, Refused<SimulatorsStartError>> {
        let request = request(caller, params.request_id)?;
        let simulator = id(&params.simulator_id)?;
        self.simulators
            .start(request, simulator)
            .await
            .map_err(Failed)?;
        Ok(EmptyResult {})
    }
}

#[async_trait]
impl Handle<SimulatorsStop> for SimulatorsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: SimulatorPowerParams,
    ) -> Result<EmptyResult, Refused<SimulatorsStopError>> {
        let request = request(caller, params.request_id)?;
        let simulator = id(&params.simulator_id)?;
        self.simulators
            .stop(request, simulator)
            .await
            .map_err(Failed)?;
        Ok(EmptyResult {})
    }
}

#[async_trait]
impl Handle<SimulatorsTap> for SimulatorsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: SimulatorTapParams,
    ) -> Result<SimulatorSpot, Refused<SimulatorsTapError>> {
        let tap = match (params.element_id, params.spot) {
            (Some(element), None) => Ask::TapElement(element),
            (None, Some(at)) => Ask::TapSpot(spot(at)?),
            _ => return Err(Odd.into()),
        };
        let request = request(caller, params.request_id)?;
        let simulator = id(&params.simulator_id)?;
        let touched = self.simulators.tap(request, simulator, tap).await;
        Ok(told::spot(touched.map_err(Failed)?))
    }
}

#[async_trait]
impl Handle<SimulatorsDrag> for SimulatorsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: SimulatorDragParams,
    ) -> Result<EmptyResult, Refused<SimulatorsDragError>> {
        let time = params
            .milliseconds
            .map_or(USUAL_DRAG, Duration::from_millis);
        if time.is_zero() || time > Duration::from_millis(MAX_SIMULATOR_DRAG_MS) {
            return Err(Odd.into());
        }
        let ask = Ask::Drag {
            from: spot(params.from)?,
            to: spot(params.to)?,
            time,
        };
        let request = request(caller, params.request_id)?;
        self.input(request, &params.simulator_id, ask).await
    }
}

#[async_trait]
impl Handle<SimulatorsTouch> for SimulatorsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: SimulatorTouchParams,
    ) -> Result<EmptyResult, Refused<SimulatorsTouchError>> {
        request(caller, params.request_id)?;
        let simulator = id(&params.simulator_id)?;
        let at = spot(params.spot)?;
        self.simulators
            .touch(&simulator, params.touch_id, params.step, at, params.lifted)
            .await
            .map_err(Failed)?;
        Ok(EmptyResult {})
    }
}

#[async_trait]
impl Handle<SimulatorsFold> for SimulatorsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: SimulatorFoldParams,
    ) -> Result<EmptyResult, Refused<SimulatorsFoldError>> {
        let degrees = u8::try_from(params.degrees).ok();
        let degrees = degrees.filter(|degrees| *degrees <= FLAT).ok_or(Odd)?;
        let request = request(caller, params.request_id)?;
        self.input(request, &params.simulator_id, Ask::Fold { degrees })
            .await
    }
}

#[async_trait]
impl Handle<SimulatorsTurn> for SimulatorsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: SimulatorTurnParams,
    ) -> Result<EmptyResult, Refused<SimulatorsTurnError>> {
        let orientation = match params.orientation {
            SimulatorOrientation::Portrait => Orientation::Portrait,
            SimulatorOrientation::PortraitUpsideDown => Orientation::PortraitUpsideDown,
            SimulatorOrientation::LandscapeLeft => Orientation::LandscapeLeft,
            SimulatorOrientation::LandscapeRight => Orientation::LandscapeRight,
        };
        let request = request(caller, params.request_id)?;
        self.input(request, &params.simulator_id, Ask::Turn(orientation))
            .await
    }
}

#[async_trait]
impl Handle<SimulatorsGetLook> for SimulatorsArea {
    async fn handle(
        &self,
        _: &Caller,
        params: SimulatorParams,
    ) -> Result<SimulatorLook, Refused<SimulatorsGetLookError>> {
        let simulator = id(&params.simulator_id)?;
        let look = self.simulators.look(&simulator).await.map_err(Failed)?;
        Ok(told::look(look))
    }
}

#[async_trait]
impl Handle<SimulatorsSetLook> for SimulatorsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: SimulatorSetLookParams,
    ) -> Result<EmptyResult, Refused<SimulatorsSetLookError>> {
        let text_size = |size: SimulatorTextSize| TextSize::parse(&size.as_str().replace('_', "-"));
        let look = Look {
            appearance: params.appearance.map(|appearance| match appearance {
                SimulatorAppearance::Light => Appearance::Light,
                SimulatorAppearance::Dark => Appearance::Dark,
            }),
            text_size: params.text_size.and_then(text_size),
        };
        if look.is_empty() {
            return Err(Odd.into());
        }
        let request = request(caller, params.request_id)?;
        let simulator = id(&params.simulator_id)?;
        self.simulators
            .set_look(request, simulator, look)
            .await
            .map_err(Failed)?;
        Ok(EmptyResult {})
    }
}

#[async_trait]
impl Handle<SimulatorsRepair> for SimulatorsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: SimulatorPowerParams,
    ) -> Result<EmptyResult, Refused<SimulatorsRepairError>> {
        let request = request(caller, params.request_id)?;
        let simulator = id(&params.simulator_id)?;
        self.simulators
            .repair(request, simulator)
            .await
            .map_err(Failed)?;
        Ok(EmptyResult {})
    }
}

#[async_trait]
impl Handle<SimulatorsType> for SimulatorsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: SimulatorTypeParams,
    ) -> Result<EmptyResult, Refused<SimulatorsTypeError>> {
        if params.text.is_empty() || params.text.len() > MAX_SIMULATOR_TEXT_BYTES {
            return Err(Odd.into());
        }
        let by_keys = params.by_keys.unwrap_or_default();
        if by_keys && params.text.chars().count() > MAX_SIMULATOR_KEYS {
            return Err(Odd.into());
        }
        let request = request(caller, params.request_id)?;
        let ask = Ask::Type {
            text: params.text,
            by_keys,
        };
        self.input(request, &params.simulator_id, ask).await
    }
}

#[async_trait]
impl Handle<SimulatorsPress> for SimulatorsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: SimulatorPressParams,
    ) -> Result<EmptyResult, Refused<SimulatorsPressError>> {
        let button = match params.button {
            SimulatorButton::Home => Button::Home,
            SimulatorButton::Side => Button::Side,
            SimulatorButton::Delete => Button::Delete,
            SimulatorButton::Return => Button::Return,
        };
        let request = request(caller, params.request_id)?;
        self.input(request, &params.simulator_id, Ask::Press(button))
            .await
    }
}

#[async_trait]
impl Handle<SimulatorsInstall> for SimulatorsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: SimulatorsInstallParams,
    ) -> Result<EmptyResult, Refused<SimulatorsInstallError>> {
        let part = match params.part {
            SimulatorsPart::System => Part::System,
            SimulatorsPart::Phone => Part::Phone,
            SimulatorsPart::Helper => Part::Helper,
        };
        let request = request(caller, params.request_id)?;
        self.simulators
            .install(request, part)
            .await
            .map_err(Failed)?;
        Ok(EmptyResult {})
    }
}

#[async_trait]
impl Handle<SimulatorsCancelInstall> for SimulatorsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: SimulatorsCancelInstallParams,
    ) -> Result<EmptyResult, Refused<SimulatorsCancelInstallError>> {
        let request = request(caller, params.request_id)?;
        self.simulators
            .cancel_install(request)
            .await
            .map_err(Failed)?;
        Ok(EmptyResult {})
    }
}
