mod command;
mod displayable;
mod form;
mod key_dispatcher;

use wie_midp::classes::net::wie::MIDPKeyCode;

pub use self::{command::Command, displayable::Displayable, form::Form, key_dispatcher::KeyDispatcher};

pub const KEY_CODES: [(MIDPKeyCode, i32); 7] = [
    (MIDPKeyCode::UP, -59),
    (MIDPKeyCode::DOWN, -60),
    (MIDPKeyCode::LEFT, -61),
    (MIDPKeyCode::RIGHT, -62),
    (MIDPKeyCode::FIRE, -26),
    (MIDPKeyCode::LEFT_SOFT_KEY, -1),
    (MIDPKeyCode::RIGHT_SOFT_KEY, -4),
];
