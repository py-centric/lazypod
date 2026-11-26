// Copyright (C) 2026 lazypod contributors
// SPDX-License-Identifier: AGPL-3.0-only

//! Lazypod Desktop (GPUI) application entrypoint.

mod app;
mod graph_model;
mod input;
mod inspect_client;
mod state;
mod terminal;
mod theme;
mod views;

use std::sync::Arc;

use gpui::{px, size, AppContext, Bounds, WindowBounds, WindowOptions};

use crate::app::LazypodDesktop;

fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .init();

    let tokio_rt = Arc::new(
        tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .expect("create tokio runtime"),
    );

    gpui_platform::application().run(move |cx: &mut gpui::App| {
        pc_gpui_kit::init_pc_theme(cx, pc_gpui_kit::PcThemeMode::Dark, false);
        let bounds = Bounds::centered(None, size(px(1360.0), px(860.0)), cx);
        let rt = Arc::clone(&tokio_rt);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                ..Default::default()
            },
            move |window, cx| {
                cx.new(|cx| {
                    let view = LazypodDesktop::new(rt, cx);
                    view.focus_handle.focus(window, cx);
                    view
                })
            },
        )
        .expect("open lazypod desktop window");
    });
}
