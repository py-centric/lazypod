# Lazypod Design System (`design.md`)

Constitutional TUI & UI design specification (`PYC-DESIGN-SYS-01`).

## 1. Terminal UI (Ratatui) Standards
- **Minimum Terminal Size**: Gracefully render a centered resize notice below `40x12` rather than panicking or collapsing widgets.
- **`NO_COLOR` Compliance**: Respect `std::env::var_os("NO_COLOR").is_some()` across all TUI panels, gauges, sparklines, and status badges; rely on `Modifier::BOLD`, `Modifier::DIM`, and `Modifier::REVERSED` when color is disabled.
- **Box-Drawing Elevation**: Use `Borders::ALL` with `BorderType::Rounded` for primary dashboard cards and tables.
- **Tabular Numerals & Alignment**: Right-align numeric percentages, byte counters, and PIDs (`{:>5.1}%`, `{:>4}`) so live updates never jitter column widths.
- **Keyboard Ergonomics**: Dual Vim (`h`/`j`/`k`/`l`, `g`/`G`) and Arrow key navigation, `?` help overlay, `b` to toggle the unified `btop`/`btm`-style host & pod/container resource dashboard, `r` to refresh, `Esc`/`q` to close or quit.

## 2. Attribution
- Render `Built by PyCentric` in the primary TUI header bar.

## 3. Flutter Client (`apps/mobile`, Deferred)
- When `apps/mobile` is promoted for release, enforce 4-tier `AdaptiveWorkspaceShell` (`< 600dp`, `600-839dp`, `840-1199dp`, `>= 1200dp` collapsible docked sidebar), `Theme.of(context).colorScheme` tokens (zero raw `Colors.*` or `Color(0x...)`), `FontFeature.tabularFigures()`, and `PyCentricFooterWidget`.
