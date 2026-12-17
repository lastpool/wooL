//! The on/off switches (`WOOL_...`) with a default of their own: read
//! with [`read`], and said in their startup line with [`Switch::said`], so a
//! player's log shows each one's setting and whether it is the default or
//! the environment's. The values are `wool_shader::switch_value`'s: `0`,
//! `off`, `false` or `no` off, `1`, `on`, `true` or `yes` on; unset or
//! empty is the default, and another value is warned of and is the default.

/// A switch's setting, and whether the environment gave it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Switch {
    pub(crate) on: bool,
    /// From the environment; else the default.
    pub(crate) set: bool,
}

/// `name`'s setting from the environment, `default` when it does not say.
pub(crate) fn read(name: &str, default: bool) -> Switch {
    of(name, std::env::var(name).ok().as_deref(), default)
}

/// [`read`] of a value.
pub(crate) fn of(name: &str, value: Option<&str>, default: bool) -> Switch {
    match wool_shader::switch_value(value) {
        Some(on) => Switch { on, set: true },
        None => {
            if let Some(value) = value.filter(|v| !v.trim().is_empty()) {
                tracing::warn!(
                    value,
                    "{name}: not 0, off, false, no, 1, on, true or yes; the default ({}) taken",
                    if default { "on" } else { "off" }
                );
            }
            Switch { on: default, set: false }
        }
    }
}

impl Switch {
    /// For the startup line: `on` or `off`, and where from, with how to
    /// change it when it is the default.
    pub(crate) fn said(self, name: &str) -> String {
        match (self.on, self.set) {
            (true, false) => format!("on (the default; {name}=0 turns it off)"),
            (false, false) => format!("off (the default; {name}=1 turns it on)"),
            (true, true) => format!("on (from the environment, {name})"),
            (false, true) => format!("off (from the environment, {name})"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unset_is_the_default_and_values_say_on_or_off() {
        for default in [false, true] {
            for value in [None, Some(""), Some("  "), Some("2"), Some("maybe")] {
                assert_eq!(of("WOOL_T", value, default), Switch { on: default, set: false }, "{value:?}");
            }
            for value in ["0", " 0 ", "off", "OFF", "false", "No"] {
                assert_eq!(of("WOOL_T", Some(value), default), Switch { on: false, set: true }, "{value:?}");
            }
            for value in ["1", " 1 ", "on", "ON", "true", "Yes"] {
                assert_eq!(of("WOOL_T", Some(value), default), Switch { on: true, set: true }, "{value:?}");
            }
        }
    }

    #[test]
    fn the_line_says_on_or_off_and_where_from() {
        assert_eq!(Switch { on: true, set: false }.said("WOOL_T"), "on (the default; WOOL_T=0 turns it off)");
        assert_eq!(Switch { on: false, set: false }.said("WOOL_T"), "off (the default; WOOL_T=1 turns it on)");
        assert_eq!(Switch { on: true, set: true }.said("WOOL_T"), "on (from the environment, WOOL_T)");
        assert_eq!(Switch { on: false, set: true }.said("WOOL_T"), "off (from the environment, WOOL_T)");
    }
}
