//! Prepare slack rope before the start of the recorded fall. The hands
//! holding the route in place are temporary prescribed supports. No extra
//! damping or artificial relaxation is applied to the material.
//! See the comparisons and release convention in `docs/physics/settling.tex`.

use super::{Attachment, Body, SlingLoad, StepError, World};
use crate::vec3::Vec3;

impl World {
    /// Run `steps` ordinary gravity steps of `dt_s` seconds with the named
    /// points stationary. Pass both harnesses and every guide, including
    /// moving carabiners. The other rope nodes retain their inertia. Guide
    /// passage, contact, bending, remeshing and material evolution all run.
    ///
    /// Restore the prescribed release velocities of the held points only.
    /// Interior velocities, sliding speed, rope allocation and material
    /// history are continuous across release. Reset the measurement origin
    /// and sample the smooth forces of the now mobile bodies at time zero.
    ///
    /// Use persistent attachments such as tied ends and eyes. A missing
    /// attachment or a solver error leaves the original world unchanged.
    /// With zero steps this is a no-op, including for previous observations.
    pub fn settle_for_release(
        &mut self,
        held: &[Attachment],
        steps: usize,
        dt_s: f64,
        gravity_m_s2: Vec3,
    ) -> Result<(), StepError> {
        if steps == 0 {
            return Ok(());
        }
        if !dt_s.is_finite() || dt_s <= 0.0 {
            return Err(StepError::InvalidDuration);
        }
        // Stage once for the whole interval. A failed trial must never
        // leave a climber pinned or a partially relaxed rope in the caller.
        let mut staged = self.clone();
        let mut restore = Vec::new();
        for &at in held {
            let body = staged.held_body(at)?;
            // A second visit to one eye must not overwrite its saved mass.
            if let Some(mass) = body.mass_kg.take() {
                restore.push((at, mass, body.rope_mass_kg, body.centre.velocity_m_s));
            }
            body.centre.velocity_m_s = Vec3::ZERO;
        }
        for _ in 0..steps {
            staged.step(dt_s, gravity_m_s2, |_| Ok(()))?;
        }
        for (at, mass, old_rope, velocity) in restore {
            let body = staged.held_body(at)?;
            // A split, merge or passage can change the rope mass assigned
            // to a support. Restore the hardware with its *current* share.
            let total = mass + (body.rope_mass_kg - old_rope);
            if !total.is_finite() || total <= 0.0 {
                return Err(StepError::NonFiniteMotion);
            }
            body.mass_kg = Some(total);
            body.centre.velocity_m_s = velocity;
        }
        staged.reset_release_observations();
        staged.step(0.0, gravity_m_s2, |_| Ok(()))?;
        *self = staged;
        Ok(())
    }

    fn held_body(&mut self, at: Attachment) -> Result<&mut Body, StepError> {
        self.slots
            .get_mut(at.body.slot)
            .filter(|s| s.generation == at.body.generation)
            .and_then(|s| s.body.as_mut())
            .ok_or(StepError::MissingAttachment(at))
    }

    /// A zero-duration step normally preserves the preceding impulses.
    /// Here they belong to the preparation, before the observation began.
    fn reset_release_observations(&mut self) {
        for body in self.slots.iter_mut().filter_map(|s| s.body.as_mut()) {
            body.constraint_impulse_n_s = Vec3::ZERO;
        }
        for sling in &mut self.slings {
            sling.load = SlingLoad::ZERO;
        }
        for path in &mut self.rope_paths {
            for guide in &mut path.passage {
                guide.paid_through_m = 0.0;
                guide.friction_loss_j = 0.0;
            }
        }
        self.contacts.clear();
        self.events.clear();
        self.end_events.clear();
        self.forced_merges.clear();
        self.step_intervals_s.clear();
    }
}
