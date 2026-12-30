pub const HOLD_TICKS: u8 = 5;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Modifiers {
    pub control: bool,
    pub option: bool,
    pub shift: bool,
    pub command: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AskKeys {
    #[default]
    ControlOption,
    OptionCommand,
    ControlCommand,
    ControlShift,
    OptionShift,
    Off,
}

impl AskKeys {
    pub const ALL: [Self; 6] = [
        Self::ControlOption,
        Self::OptionCommand,
        Self::ControlCommand,
        Self::ControlShift,
        Self::OptionShift,
        Self::Off,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::ControlOption => "control-option",
            Self::OptionCommand => "option-command",
            Self::ControlCommand => "control-command",
            Self::ControlShift => "control-shift",
            Self::OptionShift => "option-shift",
            Self::Off => "off",
        }
    }

    pub fn named(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|keys| keys.name() == name)
    }

    pub fn read(self, down: Modifiers, presses: u32) -> Keys {
        let Modifiers {
            control,
            option,
            shift,
            command,
        } = down;
        let (first, second, others) = match self {
            Self::ControlOption => (control, option, shift || command),
            Self::OptionCommand => (option, command, control || shift),
            Self::ControlCommand => (control, command, option || shift),
            Self::ControlShift => (control, shift, option || command),
            Self::OptionShift => (option, shift, control || command),
            Self::Off => (false, false, false),
        };
        Keys {
            first,
            second,
            others,
            presses,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Keys {
    pub first: bool,
    pub second: bool,
    pub others: bool,
    pub presses: u32,
}

impl Keys {
    pub fn chord(self) -> bool {
        self.first && self.second && !self.others
    }

    fn up(self) -> bool {
        !self.first && !self.second
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Chord {
    Up { presses: u32 },
    Pressed { ticks: u8, presses: u32 },
    Held { presses: u32 },
    Spent,
}

impl Default for Chord {
    fn default() -> Self {
        Self::Up { presses: 0 }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Told {
    Held,
    LetGo,
    Cancelled,
}

impl Chord {
    pub fn next(self, keys: Keys, free: bool) -> (Self, Option<Told>) {
        let up = Self::Up {
            presses: keys.presses,
        };
        match self {
            Self::Up { presses } if keys.chord() && presses == keys.presses => (
                Self::Pressed {
                    ticks: 0,
                    presses: keys.presses,
                },
                None,
            ),
            Self::Up { .. } if keys.first && keys.second => (Self::Spent, None),
            Self::Up { .. } => (up, None),
            Self::Pressed { presses, .. } if keys.others || presses != keys.presses => {
                (Self::Spent, None)
            }
            Self::Pressed { .. } if !keys.chord() => (up, None),
            Self::Pressed { ticks, presses } => {
                let ticks = ticks.saturating_add(1).min(HOLD_TICKS);
                if ticks == HOLD_TICKS && free {
                    (Self::Held { presses }, Some(Told::Held))
                } else {
                    (Self::Pressed { ticks, presses }, None)
                }
            }
            Self::Held { presses } if keys.others || presses != keys.presses => {
                (Self::Spent, Some(Told::Cancelled))
            }
            Self::Held { .. } if keys.up() => (up, Some(Told::LetGo)),
            Self::Held { .. } if !keys.chord() => (Self::Spent, Some(Told::LetGo)),
            Self::Held { presses } => (Self::Held { presses }, None),
            Self::Spent if keys.up() => (up, None),
            Self::Spent => (Self::Spent, None),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoPicture {
    NotAllowed,
    Failed,
}
