//! The one sensor of which apps use the microphone (specs/1293-meetings, R-11), for alerts
//! (specs/1291-alerts, R-60) and for meetings, each with its own rule on top.

use std::sync::Arc;

use hyperme_core::call_sense::CallSense;

#[cfg(feature = "rig")]
pub(crate) use crate::rig::call::now;
/// The moment now, on the clock of the sensor's readings.
#[cfg(not(feature = "rig"))]
pub(crate) use hyperme_platform::call_sense::macos::now;

/// The sensor. `setup` makes it once and the app manages it as `Arc<dyn CallSense>` for as long as
/// it runs, with meetings off too; it reads nothing before its first reader. A rig build has a
/// scripted one: what the machine's other programs do must not reach a test. It has the real one
/// only when a scenario asks, which runs on a hosted Mac alone.
pub(crate) fn make() -> Arc<dyn CallSense> {
    #[cfg(feature = "rig")]
    if !crate::rig::call::is_real() {
        return Arc::new(crate::rig::call::ScriptedCalls);
    }
    Arc::new(hyperme_platform::call_sense::macos::MacCallSense::of_this_mac())
}
