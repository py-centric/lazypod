// Copyright (C) 2026 lazypod contributors
// SPDX-License-Identifier: AGPL-3.0-only

use crate::action::Action;
use lazypod_core::event::CoreEvent;

use super::{dispatcher, input, mouse, stats_dispatcher, App};

impl App {
    /// Process an Action message from the event channel.
    pub fn update(&mut self, action: Action) {
        match action {
            Action::Quit => {
                self.should_quit = true;
            }
            Action::Redraw => (),
            Action::Tick => {
                if self.show_dashboard {
                    self.stats_tick_counter = self.stats_tick_counter.wrapping_add(1);
                    if self.stats_tick_counter.is_multiple_of(8) {
                        stats_dispatcher::trigger_refresh_stats(self);
                    }
                }
            }
            Action::StatsUpdated(snapshot) => {
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                let cpu_pt = snapshot.host.cpu_percent.clamp(0.0, 100.0).round() as u64;
                self.host_cpu_history.push(cpu_pt);
                if self.host_cpu_history.len() > 60 {
                    let excess = self.host_cpu_history.len() - 60;
                    self.host_cpu_history.drain(..excess);
                }
                self.stats_snapshot = snapshot;
            }
            Action::VolumeSizesUpdated(sizes) => {
                self.volume_sizes = sizes;
            }
            Action::Core(CoreEvent::Snapshot {
                running,
                stopped,
                images,
                volumes,
                networks,
                pods,
                ..
            }) => {
                self.running = running;
                self.stopped = stopped;
                self.images = images;
                self.volumes = volumes;
                self.networks = networks;
                self.pods = pods;
                self.running_index =
                    std::cmp::min(self.running_index, self.running.len().saturating_sub(1));
                self.stopped_index =
                    std::cmp::min(self.stopped_index, self.stopped.len().saturating_sub(1));
                self.images_index =
                    std::cmp::min(self.images_index, self.images.len().saturating_sub(1));
                self.volumes_index =
                    std::cmp::min(self.volumes_index, self.volumes.len().saturating_sub(1));
                self.networks_index =
                    std::cmp::min(self.networks_index, self.networks.len().saturating_sub(1));
                self.pods_index = std::cmp::min(self.pods_index, self.pods.len().saturating_sub(1));

                self.load_current_index();
                dispatcher::trigger_fetch_logs(self);
                stats_dispatcher::trigger_refresh_stats(self);
                stats_dispatcher::trigger_volume_sizes(self);
            }
            Action::Core(CoreEvent::LogsRefreshed { logs }) => {
                self.container_logs = logs;
                if self.logs_focused && self.container_logs.is_empty() {
                    self.logs_state.select(None);
                } else if self.logs_focused {
                    let max = self.container_logs.len().saturating_sub(1);
                    if let Some(sel) = self.logs_state.selected() {
                        self.logs_state.select(Some(std::cmp::min(sel, max)));
                    } else {
                        self.logs_state.select(Some(max));
                    }
                } else {
                    self.logs_state.select(None);
                }
            }
            Action::Core(CoreEvent::SearchResults { results }) => {
                if let Some(form) = &mut self.search_image_form {
                    form.results = results;
                    form.selected = 0;
                    form.is_searching = false;
                }
            }
            Action::Core(CoreEvent::InspectResult { output }) => {
                self.inspect_popup = Some(output);
                self.inspect_scroll = 0;
            }
            Action::Core(CoreEvent::ImageHistoryRefreshed { history }) => {
                self.image_history = history;
            }
            Action::Core(CoreEvent::PruneComplete { message }) => {
                self.status_message = Some(message);
                dispatcher::trigger_refresh_data(self);
            }
            Action::Core(CoreEvent::PullComplete) => {
                self.is_pulling = false;
                self.direct_pull_form = None;
                self.search_image_form = None;
                dispatcher::trigger_refresh_data(self);
            }
            Action::Core(CoreEvent::ActionComplete) => {
                self.status_message = None;
                dispatcher::trigger_refresh_data(self);
            }
            Action::Core(CoreEvent::Error { message }) => {
                self.propagate_error(message);
            }
            Action::Key(k) => input::handle_key(self, k),
            Action::Mouse(m) => mouse::handle_mouse(self, m),
        }
    }
}
