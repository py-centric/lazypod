use crossterm::event::{KeyEvent, MouseEvent};
use lazypod_core::event::CoreEvent;

/// Terminal application action.
///
/// UI-internal events (tick, input, redraw) are carried natively; all
/// engine-domain outcomes arrive wrapped in [`Action::Core`] as a
/// serializable [`CoreEvent`].
#[derive(Debug, Clone, PartialEq)]
#[allow(clippy::enum_variant_names)]
pub enum Action {
    Tick,
    Quit,
    Redraw,
    Key(KeyEvent),
    Mouse(MouseEvent),
    Core(CoreEvent),
    StatsUpdated(lazypod_core::models::ResourceStatsSnapshot),
    VolumeSizesUpdated(std::collections::HashMap<String, u64>),
}

impl From<CoreEvent> for Action {
    fn from(event: CoreEvent) -> Self {
        Self::Core(event)
    }
}
