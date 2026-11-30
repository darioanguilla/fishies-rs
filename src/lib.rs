//! fishies - an aquarium/sea animation in ASCII art.
//!
//! Rust port of the Perl `fishies` script, itself a variant of Asciiquarium
//! by Kirk Baucom (most ASCII art by Joan Stark), with a transparent
//! background. Licensed under the GNU GPL, version 2 or later.
//!
//! This library holds the simulation and rendering logic, shared between the
//! terminal binary and the WebAssembly web version.

pub mod art;
pub mod color;
pub mod engine;
pub mod graphics;
pub mod objects;
pub mod pixel_art;
pub mod view;

pub use view::View;

/// Same pace as curses `halfdelay(1)` in the original: 100 ms per tick.
pub use web_time::Duration;
pub const TICK: Duration = Duration::from_millis(100);

/// How long a status message stays visible.
pub const MESSAGE_TIME: Duration = Duration::from_secs(4);
