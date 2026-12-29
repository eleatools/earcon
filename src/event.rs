use std::{fmt, str::FromStr};

macro_rules! events {
    ($($(#[$doc:meta])* $variant:ident => $name:literal),+ $(,)?) => {
        /// Something that happened in an application.
        ///
        /// New events may be added, so a `match` on this needs a fallback arm.
        #[non_exhaustive]
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
        pub enum Event { $($(#[$doc])* $variant),+ }

        impl Event {
            /// Every event, in declaration order.
            pub const ALL: &'static [Event] = &[$(Event::$variant),+];

            /// The event's kebab-case name, as accepted by [`str::parse`].
            pub const fn name(self) -> &'static str {
                match self { $(Event::$variant => $name),+ }
            }
        }
    };
}

events! {
    /// Neutral information.
    Info => "info",
    /// Something worked.
    Success => "success",
    /// Something needs attention soon.
    Warning => "warning",
    /// Something failed.
    Error => "error",
    /// Something is critical or destructive.
    Danger => "danger",
    /// A button press.
    Click => "click",
    /// A switch turned on.
    ToggleOn => "toggle-on",
    /// A switch turned off.
    ToggleOff => "toggle-off",
    /// A panel, menu or window opened.
    Open => "open",
    /// A panel, menu or window closed.
    Close => "close",
    /// An item was selected.
    Select => "select",
    /// An item was deleted.
    Delete => "delete",
    /// An action is not available, such as a disabled button.
    Denied => "denied",
    /// A general notification.
    Notification => "notification",
    /// A message arrived.
    Message => "message",
    /// A message was sent.
    Send => "send",
    /// A task or recording started.
    Start => "start",
    /// A recording or running task was ended on purpose.
    Stop => "stop",
    /// A longer task finished.
    Complete => "complete",
    /// A task was cancelled.
    Cancel => "cancel",
    /// A device or service connected.
    Connect => "connect",
    /// A device or service disconnected.
    Disconnect => "disconnect",
    /// A timer or reminder is due.
    Reminder => "reminder",
}

impl fmt::Display for Event {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.pad(self.name())
    }
}

/// Returned when a string names no known [`Event`] or [`Theme`](crate::Theme).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnknownName(pub(crate) String);

impl fmt::Display for UnknownName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "unknown name: {:?}", self.0)
    }
}

impl std::error::Error for UnknownName {}

impl FromStr for Event {
    type Err = UnknownName;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Event::ALL
            .iter()
            .copied()
            .find(|event| event.name() == s)
            .ok_or_else(|| UnknownName(s.to_owned()))
    }
}
