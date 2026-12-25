//! What comes one after the other, for a gift that sends several.

use super::Scene;
use tokio_mod_core::unity;

#[derive(Default)]
pub struct Coming {
    // The world they come in, compared only
    world: usize,
    left: i32,
    // Game time of the next one
    next: f64,
}

impl Coming {
    pub const NONE: Coming = Coming { world: 0, left: 0, next: 0.0 };

    pub fn add(&mut self, scene: &Scene, count: i32) {
        let before = if self.world == scene.world as usize { self.left } else { 0 };
        *self = Coming { world: scene.world as usize, left: before.saturating_add(count), ..*self };
    }

    pub fn idle(&self) -> bool {
        self.left <= 0
    }

    /// Whether the next one comes now, so many seconds after the last. None come while the player can't act.
    pub fn due(&mut self, scene: &Scene, every: f64) -> Result<bool, String> {
        let now = f64::from(unity::time()?);
        if self.world != scene.world as usize {
            self.left = 0;
        }
        if self.idle() || now < self.next || scene.blocked()? {
            return Ok(false);
        }
        self.left -= 1;
        self.next = now + every;
        Ok(true)
    }

    /// The one that was due couldn't come: it's still to.
    pub fn later(&mut self) {
        self.left += 1;
    }
}
