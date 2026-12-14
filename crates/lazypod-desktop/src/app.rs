// Copyright (C) 2026 lazypod contributors
// SPDX-License-Identifier: AGPL-3.0-only

//! Root GPUI view, Tokio async engine bridge, and keyboard/command bar.

use std::sync::Arc;

use gpui::{div, prelude::*, px, Context, FocusHandle, Focusable, SharedString, Window};
use lazypod_core::command::{self, CommandCtx};
use lazypod_core::engine::{EngineClient, LocalEngines};
use lazypod_core::models::build_resource_stats_snapshot;
use lazypod_core::{ResourceAction, ResourceKind, ResourceRef};

use crate::input;
use crate::inspect_client;
use crate::state::{DesktopState, DragTarget, NavSection, SelectedItem};
use crate::terminal::TerminalSession;
use crate::theme;
use crate::views::{dashboard, graph, inspector, resources, sidebar, terminal_pane, topbar};

pub struct LazypodDesktop {
    pub state: DesktopState,
    pub engine: Arc<dyn EngineClient>,
    pub tokio_rt: Arc<tokio::runtime::Runtime>,
    pub focus_handle: FocusHandle,
}

impl Focusable for LazypodDesktop {
    fn focus_handle(&self, _cx: &gpui::App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl LazypodDesktop {
    pub fn new(tokio_rt: Arc<tokio::runtime::Runtime>, cx: &mut Context<Self>) -> Self {
        let focus_handle = cx.focus_handle();
        let mut this = Self {
            state: DesktopState::default(),
            engine: Arc::new(LocalEngines),
            tokio_rt,
            focus_handle,
        };
        this.refresh_all(cx);
        this
    }

    pub fn refresh_all(&mut self, cx: &mut Context<Self>) {
        self.state.is_busy = true;
        "Refreshing inventory & stats...".clone_into(&mut self.state.status_message);
        let engine = Arc::clone(&self.engine);
        let engines = self.state.active_engines();
        let rt = Arc::clone(&self.tokio_rt);

        cx.spawn(async move |this, cx| {
            let result = rt
                .spawn(async move {
                    let ctx = CommandCtx::new(Arc::clone(&engine), engines.clone());
                    let (snap, host, raw_stats) = tokio::join!(
                        command::snapshot(&ctx),
                        engine.get_host_metrics(),
                        engine.get_container_stats(&engines),
                    );
                    (snap, host, raw_stats)
                })
                .await;

            let _ = this.update(cx, |this, cx| {
                this.state.is_busy = false;
                if let Ok((Ok((data, errs)), host, raw_stats)) = result {
                    this.state.running = data.running;
                    this.state.stopped = data.stopped;
                    this.state.images = data.images;
                    this.state.volumes = data.volumes;
                    this.state.networks = data.networks;
                    this.state.pods = data.pods;
                    if errs.is_empty() && this.state.available_engines.is_empty() {
                        "No container engine (podman/docker) detected on PATH. Install an engine and restart Lazypod Desktop."
                            .clone_into(&mut this.state.status_message);
                    } else if !errs.is_empty() {
                        format!(
                            "Engine unavailable: {}. Start the daemon or fix permissions, then refresh.",
                            errs.join("; ")
                        )
                        .clone_into(&mut this.state.status_message);
                    } else {
                        let mut all_containers = this.state.running.clone();
                        all_containers.extend(this.state.stopped.clone());
                        this.state.stats_snapshot = build_resource_stats_snapshot(
                            host,
                            &this.state.pods,
                            &all_containers,
                            raw_stats.unwrap_or_default(),
                        );
                        this.state.graph.rebuild(
                            &this.state.pods,
                            &this.state.running,
                            &this.state.stopped,
                            &this.state.images,
                            &this.state.volumes,
                            &this.state.networks,
                            true,
                        );
                        "Ready".clone_into(&mut this.state.status_message);
                        this.refresh_volume_sizes(cx);
                    }
                } else {
                    "Failed to refresh inventory".clone_into(&mut this.state.status_message);
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn refresh_volume_sizes(&mut self, cx: &mut Context<Self>) {
        let targets: Vec<(String, String)> = self
            .state
            .volumes
            .iter()
            .filter(|v| !v.mountpoint.is_empty())
            .map(|v| (v.name.clone(), v.mountpoint.clone()))
            .collect();
        if targets.is_empty() {
            return;
        }
        let rt = Arc::clone(&self.tokio_rt);
        cx.spawn(async move |this, cx| {
            let sizes = rt
                .spawn(async move { inspect_client::measure_volume_sizes(targets).await })
                .await
                .unwrap_or_default();

            let _ = this.update(cx, |this, cx| {
                this.state.volume_sizes = sizes;
                cx.notify();
            });
        })
        .detach();
    }

    pub fn fetch_logs(&mut self, engine: &str, id: &str, is_pod: bool, cx: &mut Context<Self>) {
        let client = Arc::clone(&self.engine);
        let engine = engine.to_owned();
        let id = id.to_owned();
        let rt = Arc::clone(&self.tokio_rt);
        cx.spawn(async move |this, cx| {
            let logs = rt
                .spawn(async move {
                    if is_pod {
                        client
                            .get_pod_logs(&engine, &id, 100)
                            .await
                            .unwrap_or_default()
                    } else {
                        client
                            .get_container_logs(&engine, &id, 100)
                            .await
                            .unwrap_or_default()
                    }
                })
                .await
                .unwrap_or_default();
            let _ = this.update(cx, |this, cx| {
                this.state.logs = logs;
                cx.notify();
            });
        })
        .detach();
    }

    pub fn select_resource(&mut self, item: SelectedItem, engine: &str, cx: &mut Context<Self>) {
        self.state.selected = Some(item.clone());
        self.state.inspect_json = None;
        self.state.inspect_raw = Some("Loading configuration...".to_owned());
        self.state.logs.clear();
        cx.notify();

        let eng = engine.to_owned();
        let rt = Arc::clone(&self.tokio_rt);
        let item_for_inspect = item.clone();
        cx.spawn(async move |this, cx| {
            let (parsed, raw) = rt
                .spawn(
                    async move { inspect_client::fetch_inspect_json(eng, item_for_inspect).await },
                )
                .await
                .unwrap_or((None, None));
            let _ = this.update(cx, |this, cx| {
                if this.state.selected.as_ref() == Some(&item) {
                    this.state.inspect_json = parsed;
                    this.state.inspect_raw = raw;
                    cx.notify();
                }
            });
        })
        .detach();

        match &self.state.selected {
            Some(SelectedItem::Container(cid)) => {
                let cid = cid.clone();
                self.fetch_logs(engine, &cid, false, cx);
            }
            Some(SelectedItem::Pod(pid)) => {
                let pid = pid.clone();
                self.fetch_logs(engine, &pid, true, cx);
            }
            _ => {}
        }
    }

    pub fn run_action(
        &mut self,
        kind_str: &'static str,
        engine: &str,
        id: &str,
        action: ResourceAction,
        cx: &mut Context<Self>,
    ) {
        let kind = match kind_str {
            "container" => ResourceKind::Container,
            "pod" => ResourceKind::Pod,
            "image" => ResourceKind::Image,
            "volume" => ResourceKind::Volume,
            _ => ResourceKind::Network,
        };
        let reference = ResourceRef {
            kind,
            engine: engine.to_owned(),
            id: id.to_owned(),
        };
        let ctx = CommandCtx::new(Arc::clone(&self.engine), self.state.active_engines());
        let rt = Arc::clone(&self.tokio_rt);
        self.state.status_message = format!("Executing {action:?}...");
        cx.notify();

        cx.spawn(async move |this, cx| {
            let res = rt
                .spawn(async move { command::apply_action(&ctx, &reference, action).await })
                .await;
            let _ = this.update(cx, |this, cx| {
                match res {
                    Ok(Ok(())) => this.refresh_all(cx),
                    Ok(Err(e)) => this.state.status_message = format!("Action error: {e}"),
                    Err(e) => this.state.status_message = format!("Task error: {e}"),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn prune_section(&mut self, cx: &mut Context<Self>) {
        let section = self.state.section;
        let engine = Arc::clone(&self.engine);
        let engines = self.state.active_engines();
        let rt = Arc::clone(&self.tokio_rt);
        "Pruning orphaned resources...".clone_into(&mut self.state.status_message);
        cx.notify();

        cx.spawn(async move |this, cx| {
            let res = rt
                .spawn(async move {
                    match section {
                        NavSection::Images => engine.prune_images(&engines, false).await,
                        NavSection::Volumes => engine.prune_volumes(&engines).await,
                        NavSection::Networks => engine.prune_networks(&engines).await,
                        _ => Ok("Select Images, Volumes, or Networks to prune.".to_owned()),
                    }
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                match res {
                    Ok(Ok(msg)) => {
                        this.state.status_message = if msg.is_empty() {
                            "Prune complete".to_owned()
                        } else {
                            msg
                        };
                        this.refresh_all(cx);
                    }
                    Ok(Err(e)) => this.state.status_message = format!("Prune error: {e}"),
                    Err(e) => this.state.status_message = format!("Task error: {e}"),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn open_terminal_exec(&mut self, engine: &str, id: &str, cx: &mut Context<Self>) {
        match TerminalSession::spawn(engine, id, 110, 16) {
            Ok(session) => {
                self.state.status_message = format!("Embedded shell opened: {}", session.title);
                self.state.terminal = Some(session);
                self.state.terminal_focused = true;
                let rt = Arc::clone(&self.tokio_rt);
                cx.spawn(async move |this, cx| loop {
                    rt.spawn(async {
                        tokio::time::sleep(std::time::Duration::from_millis(40)).await;
                    })
                    .await
                    .ok();
                    let keep_going = this
                        .update(cx, |this, cx| {
                            if this.state.terminal.is_some() {
                                cx.notify();
                                true
                            } else {
                                false
                            }
                        })
                        .unwrap_or(false);
                    if !keep_going {
                        break;
                    }
                })
                .detach();
            }
            Err(e) => {
                self.state.status_message = format!("Shell error: {e}");
            }
        }
        cx.notify();
    }

    fn on_key_down(
        &mut self,
        event: &gpui::KeyDownEvent,
        _win: &mut Window,
        cx: &mut Context<Self>,
    ) {
        input::handle_key_down(self, event, cx);
    }

    fn on_mouse_move(
        &mut self,
        ev: &gpui::MouseMoveEvent,
        _win: &mut Window,
        cx: &mut Context<Self>,
    ) {
        input::handle_mouse_move(self, ev, cx);
    }
}

impl Render for LazypodDesktop {
    #[allow(clippy::too_many_lines)]
    fn render(&mut self, _win: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let top_bar = topbar::render_top_bar(self, cx);
        let st = &self.state;
        let show_inspector = st.selected.is_some()
            || !matches!(st.section, NavSection::Dashboard | NavSection::Graph);

        let center_view = match st.section {
            NavSection::Dashboard => div()
                .flex_1()
                .h_full()
                .overflow_hidden()
                .child(dashboard::render_dashboard(self, cx)),
            NavSection::Graph => div()
                .flex_1()
                .h_full()
                .overflow_hidden()
                .child(graph::render_graph(self, cx)),
            _ => div()
                .flex_1()
                .h_full()
                .overflow_hidden()
                .child(resources::render_resource_list(self, cx)),
        };

        let main_area = div()
            .flex()
            .flex_1()
            .h_full()
            .overflow_hidden()
            .child(center_view)
            .when(show_inspector, |row| {
                let start_w = st.inspector_width;
                row.child(
                    div()
                        .id("inspector-splitter")
                        .w(px(5.0))
                        .h_full()
                        .bg(theme::border())
                        .hover(|s| s.bg(theme::accent()))
                        .cursor_col_resize()
                        .on_mouse_down(
                            gpui::MouseButton::Left,
                            cx.listener(move |this, ev: &gpui::MouseDownEvent, _win, _cx| {
                                this.state.active_drag = Some(DragTarget::InspectorResize {
                                    start_x: ev.position.x.into(),
                                    start_w,
                                });
                            }),
                        ),
                )
                .child(inspector::render_inspector(self, cx))
            });

        let status_bar = div()
            .flex()
            .items_center()
            .justify_between()
            .px_4()
            .py_1()
            .bg(theme::bg_surface())
            .border_t_1()
            .border_color(theme::border())
            .text_xs()
            .text_color(theme::muted())
            .child(st.status_message.clone())
            .child("Lazypod Desktop (GPUI) | Built by PyCentric");

        let sidebar_w = st.sidebar_width;
        let sidebar_collapsed = st.sidebar_collapsed;
        let has_terminal = st.terminal.is_some();
        let term_h = st.terminal_height;

        div()
            .id("lazypod-root")
            .track_focus(&self.focus_handle)
            .on_key_down(cx.listener(Self::on_key_down))
            .on_mouse_down(
                gpui::MouseButton::Left,
                cx.listener(|this, _ev, _win, cx| {
                    if this.state.terminal_focused {
                        this.state.terminal_focused = false;
                        cx.notify();
                    }
                }),
            )
            .on_mouse_move(cx.listener(Self::on_mouse_move))
            .on_mouse_up(
                gpui::MouseButton::Left,
                cx.listener(|this, _ev, _win, _cx| {
                    this.state.active_drag = None;
                }),
            )
            .flex()
            .size_full()
            .bg(theme::bg_base())
            .text_color(theme::text())
            .child(sidebar::render_sidebar(self, cx))
            .when(!sidebar_collapsed, |root| {
                root.child(
                    div()
                        .id(SharedString::from("sidebar-splitter"))
                        .w(px(5.0))
                        .h_full()
                        .bg(theme::border())
                        .hover(|s| s.bg(theme::accent()))
                        .cursor_col_resize()
                        .on_mouse_down(
                            gpui::MouseButton::Left,
                            cx.listener(move |this, ev: &gpui::MouseDownEvent, _win, _cx| {
                                this.state.active_drag = Some(DragTarget::SidebarResize {
                                    start_x: ev.position.x.into(),
                                    start_w: sidebar_w,
                                });
                            }),
                        ),
                )
            })
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .h_full()
                    .overflow_hidden()
                    .child(top_bar)
                    .child(main_area)
                    .when(has_terminal, |col| {
                        col.child(
                            div()
                                .id("terminal-splitter")
                                .w_full()
                                .h(px(5.0))
                                .bg(theme::border())
                                .hover(|s| s.bg(theme::accent()))
                                .cursor_row_resize()
                                .on_mouse_down(
                                    gpui::MouseButton::Left,
                                    cx.listener(
                                        move |this, ev: &gpui::MouseDownEvent, _win, _cx| {
                                            this.state.active_drag =
                                                Some(DragTarget::TerminalResize {
                                                    start_y: ev.position.y.into(),
                                                    start_h: term_h,
                                                });
                                        },
                                    ),
                                ),
                        )
                        .child(terminal_pane::render_terminal_pane(self, cx))
                    })
                    .child(status_bar),
            )
    }
}
