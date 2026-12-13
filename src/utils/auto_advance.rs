//! Auto Advance: pauses the game once the main RNG reaches a target advance.

use crate::ctr::{
    self,
    hid::{self, Button},
};
use crate::draw::{GREEN, MUTED_CYAN, RED};

// Shared with the pause loop in `hook::present`. Both run on the game's present thread.
static mut PAUSE_REQUESTED: bool = false;
static mut UNPAUSED: bool = false;

/// Whether a target was reached since the last call.
pub fn take_pause_request() -> bool {
    unsafe { core::mem::replace(&mut PAUSE_REQUESTED, false) }
}

/// Called by the pause loop when the game is unpaused, so a reached target is cleared.
pub fn on_unpause() {
    unsafe { UNPAUSED = true };
}

fn take_unpaused() -> bool {
    unsafe { core::mem::replace(&mut UNPAUSED, false) }
}

pub struct AutoAdvance {
    target: Option<u32>,
    /// The new target being edited. `None` follows the current advance, so it starts prefilled.
    input: Option<u32>,
    step: u32,
}

impl Default for AutoAdvance {
    fn default() -> Self {
        Self {
            target: None,
            input: None,
            step: 1,
        }
    }
}

impl AutoAdvance {
    /// Pauses the game once `advances` reaches the target.
    /// The target stays, so it can be seen while paused, and is cleared when the game is unpaused.
    /// Call this every frame, even while the overlay is hidden.
    pub fn check(&mut self, advances: u32) {
        let Some(target) = self.target else {
            take_unpaused();
            return;
        };

        if advances < target {
            // An unpause before the target is reached (e.g. a manual pause) keeps it.
            take_unpaused();
            return;
        }

        if take_unpaused() {
            self.target = None;
            self.input = None;
        } else {
            unsafe { PAUSE_REQUESTED = true };
        }
    }

    /// The new target, never below the current advance.
    fn input(&self, advances: u32) -> u32 {
        self.input.map_or(advances, |input| input.max(advances))
    }

    pub fn update_and_draw(&mut self, advances: u32, is_locked: bool) {
        if !is_locked {
            let input = self.input(advances);
            if hid::is_just_pressed(Button::Dup) {
                self.input = Some(input.saturating_add(self.step));
            } else if hid::is_just_pressed(Button::Ddown) {
                self.input = Some(input.saturating_sub(self.step));
            } else if hid::is_just_pressed(Button::Select) {
                self.step = if self.step == 1 { 1_000_000 } else { self.step / 10 };
            } else if hid::is_just_pressed(Button::Start) && input > advances {
                // Past targets are ignored, so starting the Start+Up hide combo with Start can't pause the game.
                self.target = Some(input);
            }
        }

        ctr::println!("Advances: {}", advances);
        ctr::print!("Target: ");
        match self.target {
            // Green while ahead, cyan when paused exactly on it, red when paused past it.
            Some(target) => {
                let color = match target.cmp(&advances) {
                    core::cmp::Ordering::Greater => GREEN,
                    core::cmp::Ordering::Equal => MUTED_CYAN,
                    core::cmp::Ordering::Less => RED,
                };
                ctr::println!(color = color, "{}", target);
            }
            None => ctr::println!("None"),
        }
        ctr::println!("");
        ctr::println!("New target: {}", self.input(advances));
        ctr::println!("[^]/[v] +/- {}", self.step);
        ctr::println!("[Select] Change step");
        ctr::println!("[Start] Set target");
    }
}

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn should_pause_on_target_until_unpaused() {
        let mut auto_advance = AutoAdvance {
            target: Some(100),
            input: Some(100),
            ..Default::default()
        };

        // A manual pause and unpause before the target keeps it.
        on_unpause();
        auto_advance.check(99);
        assert!(!take_pause_request());
        assert_eq!(auto_advance.target, Some(100));

        // Overshooting still pauses, and keeps asking while paused (frame advancing).
        auto_advance.check(102);
        assert!(take_pause_request());
        assert!(!take_pause_request());
        auto_advance.check(103);
        assert!(take_pause_request());
        assert_eq!(auto_advance.target, Some(100));

        // Unpausing clears it, and the new target follows the current advance again.
        on_unpause();
        auto_advance.check(104);
        assert!(!take_pause_request());
        assert_eq!(auto_advance.target, None);
        assert_eq!(auto_advance.input, None);

        auto_advance.check(200);
        assert!(!take_pause_request());
    }

    #[test]
    fn input_should_follow_the_current_advance_until_edited() {
        let mut auto_advance = AutoAdvance::default();
        assert_eq!(auto_advance.input(50), 50);

        auto_advance.input = Some(80);
        assert_eq!(auto_advance.input(50), 80);
        // Never below the current advance.
        assert_eq!(auto_advance.input(90), 90);
    }
}
