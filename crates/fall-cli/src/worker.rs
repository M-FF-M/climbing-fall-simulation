//! Small, import-free Wasm boundary for the 3D worker. Each worker owns a
//! separate module instance. The caller copies the input and reads each
//! reply before making another call: Wasm memory can grow during a step.
use crate::{
    FallRun,
    run::{Batch, MAX_STEPS},
};
use serde::Serialize;
use serde_json::{Value, json};
use std::cell::RefCell;

thread_local! {
    static RUN: RefCell<Option<FallRun>> = const {RefCell::new(None)};
    static BUFFER: RefCell<Vec<u8>> = const {RefCell::new(Vec::new())};
}

/// Allocate an input slice owned by Rust. JavaScript writes UTF-8 bytes only
/// inside this slice; it never supplies a pointer back to Rust.
#[unsafe(no_mangle)]
pub extern "C" fn fall_input(length: u32) -> *mut u8 {
    BUFFER.with_borrow_mut(|b| {
        b.resize(length as usize, 0);
        b.as_mut_ptr()
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn fall_reply_ptr() -> *const u8 {
    BUFFER.with_borrow(|b| b.as_ptr())
}

#[derive(Serialize)]
struct Reply<'a> {
    #[serde(flatten)]
    batch: Batch,
    run: Value,
    // At release and termination include the full set of connections. Their
    // end times can change when a bare rope end passes through a draw.
    #[serde(skip_serializing_if = "Option::is_none")]
    scene: Option<&'a Value>,
}

fn write(value: impl Serialize) -> usize {
    BUFFER.with_borrow_mut(|b| {
        b.clear();
        serde_json::to_writer(&mut *b, &value).expect("serializable worker response");
        b.len()
    })
}

fn error(message: &str) -> usize {
    write(json!({"error":message}))
}

#[unsafe(no_mangle)]
pub extern "C" fn fall_start() -> usize {
    let input = BUFFER.with_borrow(|b| serde_json::from_slice(b));
    let result = input
        .map_err(|e| format!("invalid scenario: {e}"))
        .and_then(|s| FallRun::start(s, None));
    match result {
        Err(e) => error(&e),
        Ok((session, release)) => {
            let length = write(Reply {
                batch: Batch {
                    frames: vec![release],
                    events: Vec::new(),
                },
                run: session.status(),
                scene: Some(&session.scene),
            });
            RUN.with_borrow_mut(|r| *r = Some(session));
            length
        }
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn fall_max_steps() -> u32 {
    MAX_STEPS
}

/// Zero requests cancellation at the last accepted step. Every other request
/// advances one bounded batch. No history needs to be replayed on Stop.
#[unsafe(no_mangle)]
pub extern "C" fn fall_batch(steps: u32) -> usize {
    RUN.with_borrow_mut(|slot| {
        let Some(session) = slot.as_mut() else {
            return error("no active run");
        };
        let batch = if steps == 0 {
            session.cancel();
            Batch::default()
        } else {
            match session.advance(steps, || false) {
                Ok(batch) => batch,
                Err(e) => return error(&e),
            }
        };
        let done = !session.running();
        let length = write(Reply {
            batch,
            run: session.status(),
            scene: done.then_some(&session.scene),
        });
        if done {
            *slot = None;
        }
        length
    })
}
