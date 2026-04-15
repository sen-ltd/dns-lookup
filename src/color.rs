//! Tiny ANSI palette. Disabled if NO_COLOR is set or output isn't a TTY.
//!
//! We don't pull in a color crate for three escape codes.

use std::io::IsTerminal;

#[derive(Copy, Clone, Debug)]
pub struct Palette {
    pub enabled: bool,
}

impl Palette {
    pub fn auto() -> Self {
        let enabled = std::io::stdout().is_terminal() && std::env::var_os("NO_COLOR").is_none();
        Palette { enabled }
    }

    #[allow(dead_code)]
    pub fn off() -> Self {
        Palette { enabled: false }
    }

    pub fn dim<'a>(&self, s: &'a str) -> std::borrow::Cow<'a, str> {
        if self.enabled {
            format!("\x1b[2m{s}\x1b[0m").into()
        } else {
            s.into()
        }
    }

    pub fn bold<'a>(&self, s: &'a str) -> std::borrow::Cow<'a, str> {
        if self.enabled {
            format!("\x1b[1m{s}\x1b[0m").into()
        } else {
            s.into()
        }
    }

    pub fn cyan<'a>(&self, s: &'a str) -> std::borrow::Cow<'a, str> {
        if self.enabled {
            format!("\x1b[36m{s}\x1b[0m").into()
        } else {
            s.into()
        }
    }
}
