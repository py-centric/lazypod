/// Active resource tab in the left panel.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Tab {
    Running,
    Stopped,
    Images,
    Volumes,
    Networks,
    Pods,
}

/// An operation awaiting user confirmation in the confirmation popup.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PendingAction {
    /// A typed resource action against a single selected resource.
    Resource(lazypod_core::ResourceAction),
    /// Prune dangling images across all active engines.
    PruneDangling,
    /// Prune all unused images across all active engines.
    PruneAll,
    /// Prune unused volumes across all active engines.
    PruneVolumes,
    /// Prune unused networks across all active engines.
    PruneNetworks,
}

impl Tab {
    /// Ordered list of all tabs for keyboard navigation.
    #[must_use]
    pub fn all() -> &'static [Tab] {
        &[
            Tab::Running,
            Tab::Stopped,
            Tab::Images,
            Tab::Volumes,
            Tab::Networks,
            Tab::Pods,
        ]
    }

    /// Next tab in cyclic order.
    #[must_use]
    pub fn next(&self) -> Self {
        match self {
            Tab::Running => Tab::Stopped,
            Tab::Stopped => Tab::Images,
            Tab::Images => Tab::Volumes,
            Tab::Volumes => Tab::Networks,
            Tab::Networks => Tab::Pods,
            Tab::Pods => Tab::Running,
        }
    }

    /// Previous tab in cyclic order.
    #[must_use]
    pub fn prev(&self) -> Self {
        match self {
            Tab::Running => Tab::Pods,
            Tab::Stopped => Tab::Running,
            Tab::Images => Tab::Stopped,
            Tab::Volumes => Tab::Images,
            Tab::Networks => Tab::Volumes,
            Tab::Pods => Tab::Networks,
        }
    }
}

/// Active engine filter view.
#[derive(Default, Clone, PartialEq, Eq, Debug)]
pub enum EngineView {
    #[default]
    Both,
    Docker,
    Podman,
}

impl EngineView {
    /// Cycle to the next engine filter.
    pub fn next(&mut self) {
        *self = match self {
            EngineView::Both => EngineView::Docker,
            EngineView::Docker => EngineView::Podman,
            EngineView::Podman => EngineView::Both,
        };
    }
}

/// Active sort column in the unified btop/btm resource dashboard.
#[derive(Default, Clone, Copy, PartialEq, Eq, Debug)]
pub enum DashboardSort {
    Name,
    Status,
    #[default]
    Cpu,
    Memory,
    Network,
    Block,
    Pids,
    Volumes,
}

impl DashboardSort {
    /// Cycle to the next primary sort column.
    #[must_use]
    pub fn next(self) -> Self {
        match self {
            Self::Cpu => Self::Memory,
            Self::Memory => Self::Network,
            Self::Network => Self::Block,
            Self::Block => Self::Pids,
            Self::Pids => Self::Name,
            Self::Name => Self::Status,
            Self::Status => Self::Volumes,
            Self::Volumes => Self::Cpu,
        }
    }

    /// Whether this column defaults to descending (highest-first) when newly selected.
    #[must_use]
    pub fn default_desc(self) -> bool {
        matches!(
            self,
            Self::Cpu | Self::Memory | Self::Network | Self::Block | Self::Pids
        )
    }

    /// Short display label for the dashboard header.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Name => "NAME",
            Self::Status => "STATUS",
            Self::Cpu => "CPU%",
            Self::Memory => "MEM",
            Self::Network => "NET",
            Self::Block => "BLOCK",
            Self::Pids => "PIDS",
            Self::Volumes => "VOL",
        }
    }
}

/// Case-insensitive fuzzy subsequence matcher (`"pydb"` matches `"pycentric-dev-db-1"`).
#[must_use]
pub fn fuzzy_match(query: &str, text: &str) -> bool {
    let q = query.trim();
    if q.is_empty() {
        return true;
    }
    let mut q_chars = q.chars().flat_map(char::to_lowercase).peekable();
    for ch in text.chars().flat_map(char::to_lowercase) {
        if q_chars.peek() == Some(&ch) {
            q_chars.next();
            if q_chars.peek().is_none() {
                return true;
            }
        }
    }
    q_chars.peek().is_none()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_tab_cycle() {
        let mut tab = Tab::Running;
        tab = tab.next();
        assert_eq!(tab, Tab::Stopped);
        tab = tab.next();
        assert_eq!(tab, Tab::Images);
        tab = tab.prev();
        assert_eq!(tab, Tab::Stopped);
        tab = tab.prev();
        assert_eq!(tab, Tab::Running);
        tab = tab.prev();
        assert_eq!(tab, Tab::Pods);
    }

    #[test]
    fn test_engine_view_cycle() {
        let mut view = EngineView::Both;
        view.next();
        assert_eq!(view, EngineView::Docker);
        view.next();
        assert_eq!(view, EngineView::Podman);
        view.next();
        assert_eq!(view, EngineView::Both);
    }
}
