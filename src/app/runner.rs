// Copyright (C) 2026 lazypod contributors
// SPDX-License-Identifier: AGPL-3.0-only

use anyhow::Result;
use ratatui::{backend::Backend, Terminal};

use crate::action::Action;
use crate::events::EventHandler;
use crate::ui;

use super::{dispatcher, App};

impl App {
    /// Execute the primary interactive run loop.
    ///
    /// # Errors
    /// Returns an error if terminal rendering or raw mode setup fails.
    pub async fn run<B: Backend>(&mut self, terminal: &mut Terminal<B>) -> Result<()>
    where
        <B as Backend>::Error: Send + Sync + 'static,
    {
        let mut events = EventHandler::new(250);
        self.action_tx = Some(events.sender.clone());

        dispatcher::trigger_refresh_data(self);

        while !self.should_quit {
            terminal.draw(|f| ui::draw(f, self))?;

            if let Some(action) = events.next().await {
                if action == Action::Redraw {
                    // Reset the buffer diff state so the next draw re-emits
                    // every cell instead of only changes.
                    terminal.clear()?;
                } else {
                    self.update(action);
                }
            }

            if let Some((engine, cmd)) = self.pending_exec.take() {
                drop(events);
                self.action_tx = None;

                crossterm::terminal::disable_raw_mode()?;
                crossterm::execute!(
                    std::io::stdout(),
                    crossterm::terminal::LeaveAlternateScreen,
                    crossterm::event::DisableMouseCapture
                )?;

                let mut args = vec!["exec".to_string(), "-it".to_string(), cmd];
                let custom_cmd = self
                    .exec_form
                    .take()
                    .map_or_else(|| "/bin/sh".to_string(), |f| f.command);

                let custom_args =
                    shlex::split(&custom_cmd).unwrap_or_else(|| vec!["/bin/sh".to_string()]);
                if custom_args.is_empty() {
                    args.push("/bin/sh".to_string());
                } else {
                    args.extend(custom_args);
                }

                let mut child = std::process::Command::new(engine).args(&args).spawn()?;
                let _ = child.wait()?;

                crossterm::terminal::enable_raw_mode()?;
                crossterm::execute!(
                    std::io::stdout(),
                    crossterm::terminal::EnterAlternateScreen,
                    crossterm::event::EnableMouseCapture
                )?;
                terminal.clear()?;

                events = EventHandler::new(250);
                self.action_tx = Some(events.sender.clone());
                dispatcher::trigger_refresh_data(self);
            }
        }

        Ok(())
    }
}
