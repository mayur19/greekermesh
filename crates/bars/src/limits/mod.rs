//! Bar 6: provider limits.
//!
//! Hundreds of simulated providers, each with its own envelope (threads,
//! memory, disk, job count, weekly schedule windows, idle-only, minimum
//! price), each driven through several scenarios of offers, clock ticks,
//! finished jobs, pauses, drains, emergency stops and disables. The answer
//! key is a direct state machine of the rules in `gm_provider`. A scenario
//! passes when every event produces exactly the reference actions and an
//! independent invariant check over the product's actions finds nothing:
//! no envelope overrun, no work accepted while stopped, paused, outside
//! the schedule or below the owner's price, and nothing left running after
//! an emergency stop or disable.

pub mod gen;
pub mod reference;
pub mod run;
