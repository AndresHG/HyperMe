//! The native quick panel's C functions (spec 1049, `specs/1049-quick-panel-native/interface.md`)
//! and their main-thread wrappers, as [`crate::native_bubble`] wraps Hyper's. The Swift side
//! decides nothing (R-2): it draws the model Rust sends and reports events. What the events mean,
//! the model and the geometry function live in the app (`quick_panel.rs`), which builds on every
//! platform (R-16); only this file is macOS.

/// The event callback: a kind byte (1 to 12; 11 is unused) and UTF-8 JSON with its length.
pub type EventFn = extern "C" fn(u8, *const u8, usize);

/// Rust's geometry function, which Swift calls during a drag (interface.md, "The geometry
/// function"): the context as last sent, Hyper's frame, the panel's frame, its side, now and the
/// last hop in ms (−1 for none); out the new frame and side. Returns 0 no change, 1 moved, 2
/// hopped.
pub type GeometryFn = extern "C" fn(
    *const f64,
    usize,
    f64,
    f64,
    f64,
    f64,
    f64,
    f64,
    f64,
    f64,
    u8,
    f64,
    f64,
    *mut f64,
    *mut u8,
) -> u8;

/// Hands the bytes of one Swift event to `sink` as an owned copy. Catches any panic, so none
/// crosses into Swift; the sink must only queue the event and return (no lock, no effect).
pub fn deliver(sink: &(dyn Fn(u8, Vec<u8>) + Send + Sync), kind: u8, bytes: &[u8]) {
    let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        sink(kind, bytes.to_vec());
    }));
}

#[cfg(target_os = "macos")]
pub mod macos {
    //! The Swift panel's C functions and their main-thread wrappers.
    #![allow(unsafe_code)]

    use std::sync::OnceLock;

    use objc2::MainThreadMarker;

    use super::{EventFn, GeometryFn};

    unsafe extern "C" {
        fn hm_panel_create(event: Option<EventFn>, geometry: Option<GeometryFn>) -> bool;
        fn hm_panel_geometry_context(values: *const f64, count: usize);
        fn hm_panel_open(
            model: *const u8,
            len: usize,
            x: f64,
            y: f64,
            w: f64,
            h: f64,
            side: u8,
            parented: bool,
        );
        fn hm_panel_update(model: *const u8, len: usize);
        fn hm_panel_place(x: f64, y: f64, w: f64, h: f64, side: u8, hop: bool);
        fn hm_panel_close(cause: u8);
        fn hm_panel_focus_box(on: bool);
        fn hm_panel_is_key() -> bool;
    }

    type Sink = Box<dyn Fn(u8, Vec<u8>) + Send + Sync>;
    static SINK: OnceLock<Sink> = OnceLock::new();

    extern "C" fn on_event(kind: u8, bytes: *const u8, len: usize) {
        if let Some(sink) = SINK.get() {
            let bytes = if bytes.is_null() || len == 0 {
                &[][..]
            } else {
                // SAFETY: Swift passes its buffer and its length, valid for the call.
                unsafe { std::slice::from_raw_parts(bytes, len) }
            };
            super::deliver(sink.as_ref(), kind, bytes);
        }
    }

    /// A frame in AppKit's bottom-left screen points: x, y, width, height.
    pub type Frame = (f64, f64, f64, f64);

    /// The native panel. It holds a [`MainThreadMarker`], so it is made on the main thread and
    /// never leaves it, as every `hm_panel_*` requires.
    #[derive(Debug, Clone, Copy)]
    pub struct NativePanel {
        _main: MainThreadMarker,
    }

    impl NativePanel {
        /// Registers the event sink, which must only queue, and the geometry function. Builds no
        /// window (R-5). Once per process, on the main thread: `None` otherwise.
        pub fn create(sink: Sink, geometry: GeometryFn) -> Option<NativePanel> {
            let main = MainThreadMarker::new()?;
            SINK.set(sink).ok()?;
            // SAFETY: main thread (the marker); both are plain C functions that live as long as
            // the process.
            unsafe { hm_panel_create(Some(on_event), Some(geometry)) }
                .then_some(NativePanel { _main: main })
        }

        /// The geometry context (interface.md); Swift copies it.
        pub fn geometry_context(&self, values: &[f64]) {
            // SAFETY: main thread; Swift copies the numbers before it returns.
            unsafe { hm_panel_geometry_context(values.as_ptr(), values.len()) }
        }

        /// Shows the panel at `frame` on `side` with `model` drawn in its first frame, as a child
        /// of Hyper's panel when `parented`.
        pub fn open(&self, model: &[u8], frame: Frame, side: u8, parented: bool) {
            let (x, y, w, h) = frame;
            // SAFETY: main thread; Swift copies the bytes before it returns.
            unsafe { hm_panel_open(model.as_ptr(), model.len(), x, y, w, h, side, parented) }
        }

        pub fn update(&self, model: &[u8]) {
            // SAFETY: main thread; Swift copies the bytes before it returns.
            unsafe { hm_panel_update(model.as_ptr(), model.len()) }
        }

        pub fn place(&self, frame: Frame, side: u8, hop: bool) {
            let (x, y, w, h) = frame;
            // SAFETY: main thread.
            unsafe { hm_panel_place(x, y, w, h, side, hop) }
        }

        pub fn close(&self, cause: u8) {
            // SAFETY: main thread.
            unsafe { hm_panel_close(cause) }
        }

        pub fn focus_box(&self, on: bool) {
            // SAFETY: main thread.
            unsafe { hm_panel_focus_box(on) }
        }

        /// The panel is the key window now, or becomes it at the drop of a drag of Hyper (false while it
        /// is closed, but not while it fades out still key).
        pub fn is_key(&self) -> bool {
            // SAFETY: main thread.
            unsafe { hm_panel_is_key() }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use super::*;

    /// Spec 1049 AC-2: the callback hands an owned copy of the bytes to the sink, and a sink that
    /// panics never unwinds into Swift.
    #[test]
    fn delivery_copies_the_bytes_and_catches_a_panic() {
        let seen = Mutex::new(Vec::new());
        let sink = |kind: u8, bytes: Vec<u8>| seen.lock().unwrap().push((kind, bytes));
        let json = br#"{"n":1}"#;
        deliver(&sink, 2, json);
        deliver(&sink, 5, &[]);
        assert_eq!(
            *seen.lock().unwrap(),
            vec![(2, json.to_vec()), (5, Vec::new())]
        );
        let panics = |_: u8, _: Vec<u8>| panic!("a bug in the sink");
        deliver(&panics, 2, json);
    }
}
