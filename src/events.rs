use crate::action::Action;
use crossterm::event::{self, Event as CrosstermEvent, KeyCode, KeyModifiers};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::mpsc;

pub struct EventHandler {
    pub sender: mpsc::UnboundedSender<Action>,
    pub receiver: mpsc::UnboundedReceiver<Action>,
    stop_signal: Arc<AtomicBool>,
}

impl EventHandler {
    #[must_use]
    pub fn new(tick_rate: u64) -> Self {
        let (sender, receiver) = mpsc::unbounded_channel();
        let sender_clone = sender.clone();
        let stop_signal = Arc::new(AtomicBool::new(false));
        let stop_signal_clone = Arc::clone(&stop_signal);

        std::thread::spawn(move || {
            let tick_rate = Duration::from_millis(tick_rate);
            let mut last_tick = Instant::now();
            while !stop_signal_clone.load(Ordering::SeqCst) {
                let timeout = tick_rate
                    .checked_sub(last_tick.elapsed())
                    .unwrap_or(Duration::from_millis(0));

                if let Ok(true) = event::poll(timeout) {
                    match event::read() {
                        Ok(CrosstermEvent::Key(key)) => {
                            if key.code == KeyCode::Char('c')
                                && key.modifiers.contains(KeyModifiers::CONTROL)
                            {
                                let _ = sender_clone.send(Action::Quit);
                                break;
                            }
                            let _ = sender_clone.send(Action::Key(key));
                        }
                        Ok(CrosstermEvent::Mouse(mouse)) => {
                            let _ = sender_clone.send(Action::Mouse(mouse));
                        }
                        // Window-manager events must force a full repaint:
                        // ratatui otherwise only flushes buffer diffs, so a
                        // frame lost while the window was unfocused/mapped is
                        // never restored on its own.
                        Ok(
                            CrosstermEvent::Resize(_, _)
                            | CrosstermEvent::FocusGained
                            | CrosstermEvent::FocusLost,
                        ) => {
                            let _ = sender_clone.send(Action::Redraw);
                        }
                        Ok(CrosstermEvent::Paste(text)) => {
                            // Forms are single-line text inputs: surface a
                            // paste as one character event per codepoint so
                            // existing handlers accept it unchanged.
                            for ch in text.chars() {
                                let _ = sender_clone.send(Action::Key(
                                    crossterm::event::KeyEvent::new(
                                        KeyCode::Char(ch),
                                        KeyModifiers::empty(),
                                    ),
                                ));
                            }
                        }
                        _ => {}
                    }
                }

                if last_tick.elapsed() >= tick_rate {
                    let _ = sender_clone.send(Action::Tick);
                    last_tick = Instant::now();
                }
            }
        });

        Self {
            sender,
            receiver,
            stop_signal,
        }
    }

    pub async fn next(&mut self) -> Option<Action> {
        self.receiver.recv().await
    }
}

impl Drop for EventHandler {
    fn drop(&mut self) {
        self.stop_signal.store(true, Ordering::SeqCst);
    }
}
