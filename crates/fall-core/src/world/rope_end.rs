//! Locate arrival of a material endpoint at its outermost point carabiner.
//! Unloaded length distinguishes a coiled or slack tail from an exhausted one.
//! See `docs/physics/rope-ends.tex` for the crossing equation and reversal check.

use super::passage::RopeCell;
use super::{Attachment, RopePath, RopePathId, StepError, World, guide_friction::GuideTravel};
use crate::vec3::Vec3;

/// The two material ends, in the order used to build the routed rope.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PathEnd {
    /// Before the first guide in traversal order.
    Start,
    /// Beyond the last guide.
    Finish,
}

/// Hardware condition at the endpoint body. Independent of body mass, mesh
/// spacing and the current direction of either strand.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RopeEndKind {
    /// Free tip that can pass through the opening.
    Bare,
    /// End physically tied to its endpoint body, such as a harness.
    Tied,
    /// A stopper at the tip prevents passage through the opening.
    Blocked,
}

/// Predicted arrival at a guide in one proposed positive-duration step.
/// A bare end can clear the draw if it continues outward. A tied or blocked
/// end reaches the same geometric limit with different hardware at the eye.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RopeEndArrival {
    /// Registered path of the rope.
    pub path: RopePathId,
    /// Material end that reaches the opening.
    pub end: PathEnd,
    /// End condition supplied at registration.
    pub kind: RopeEndKind,
    /// Zero-based visit to the guide in the current path.
    pub guide_index: usize,
    /// Physical eye at arrival. Its identity survives a later change of visit index.
    pub guide: Attachment,
    /// True for passage out of the eye, false for contact that seats the tip.
    /// A grazing bare tip can later produce a distinct clearance at the same eye.
    pub clears_guide: bool,
    /// Seconds from the start of this proposed step.
    pub offset_s: f64,
    /// Unloaded m/s into the eye relative to the guide. Zero at a grazing
    /// touch where the rope comes to rest just as the tip reaches the eye.
    pub outward_speed_m_s: f64,
}

#[derive(Clone, Copy, PartialEq)]
pub(super) struct EndSeat {
    pub hit: RopeEndArrival,
    pub tip: Attachment,
    pub guide: Attachment,
    pub normal: Vec3, // last direction from eye toward the exterior strand
}

impl EndSeat {
    pub(super) fn index(self, route: &RopePath) -> usize {
        match self.hit.end {
            PathEnd::Start => 0,
            PathEnd::Finish => route.passage.len() - 1,
        }
    }

    pub(super) fn side(self) -> usize {
        usize::from(self.hit.end == PathEnd::Finish)
    }
}

impl World {
    /// True while the terminal tail is empty and its tip still occupies the eye.
    pub fn rope_end_is_seated(&self, path: RopePathId, end: PathEnd) -> bool {
        self.seats
            .iter()
            .any(|s| s.hit.path == path && s.hit.end == end)
    }

    /// Transfer the final parcel. A passing tip turns along the surviving
    /// strand. A stopper receives only the closing normal impact at the eye.
    pub(super) fn apply_end_arrival(
        &mut self,
        hit: RopeEndArrival,
        seat_normal: Option<Vec3>,
    ) -> Result<(), StepError> {
        let path = &mut self.rope_paths[hit.path.0];
        let start = hit.end == PathEnd::Start;
        let i = hit.guide_index;
        let tail_index = i + usize::from(!start);
        let tail = path.spans[tail_index];
        let keep = path.spans[i + usize::from(start)];
        if seat_normal.is_none() {
            path.spans.remove(tail_index);
            path.passage.remove(i);
            path.friction.remove(i);
        }
        // Retire only the spatial mesh. Original labels and viscoelastic
        // histories continue along the surviving span in traversal order.
        let old = &mut self.ropes[tail.0];
        let nodes = std::mem::take(&mut old.nodes);
        let mut sections = std::mem::take(&mut old.sections);
        let cells = std::mem::take(&mut old.cells);
        let old_strains = std::mem::take(&mut old.start_strains);
        let tip = nodes[if start { 0 } else { nodes.len() - 1 }];
        let rope = &mut self.ropes[keep.0];
        let side = usize::from(!start);
        let j = side * (rope.cells.len() - 1);
        let guide = rope.nodes[j + side];
        let guide_slot = guide.body.slot;
        if seat_normal.is_none() {
            rope.nodes[j + side] = tip;
        }
        let pair = [rope.nodes[j], rope.nodes[j + 1]];
        let outer = pair[1 - side];
        let original_share = rope.cells[j].kg[side];
        let eye = self.attachment_state(guide).unwrap();
        let (length, tangent) = (self.attachment_state(outer).unwrap().position_m - eye.position_m)
            .length_and_direction();
        let new_rest =
            self.ropes[keep.0].cells[j].rest_m + cells.iter().map(|c| c.rest_m).sum::<f64>();
        let stretch = length / new_rest;
        let direction = tangent.ok_or(StepError::UndefinedRopeAxis)?;
        for (t, slot) in self.trial.iter_mut().zip(&self.slots) {
            if let Some(b) = &slot.body {
                t.next = Some(b.centre);
                t.start_m = b.centre.position_m;
                t.constraint_impulse_n_s = b.constraint_impulse_n_s;
                t.mass_change_kg = 0.0;
            }
        }
        let receiver = pair[side].body.slot;
        Self::carry_mass(&mut self.trial, guide_slot, receiver, original_share);
        for (k, cell) in cells.iter().enumerate() {
            for d in 0..2 {
                // A retained eye keeps its endpoint share, as in ordinary
                // guide transfer. The exterior share moves past the eye.
                let destination = if seat_normal.is_some() { 1 - d } else { d };
                let source = nodes[k + d].body.slot;
                let share = cell.kg[d];
                Self::carry_mass(&mut self.trial, source, pair[destination].body.slot, share);
                self.ropes[keep.0].cells[j].kg[destination] += share;
            }
            for s in &mut sections[k] {
                if seat_normal.is_some() {
                    s.kg.swap(0, 1);
                }
                s.enter_element(old_strains[k], stretch - 1.0);
            }
        }
        let rope = &mut self.ropes[keep.0];
        let incoming = sections.into_iter().flatten();
        if start {
            rope.sections[j].splice(..0, incoming);
        } else {
            rope.sections[j].extend(incoming);
        }
        rope.cells[j].reduce_sections(&mut rope.sections[j])?;
        rope.cells[j].rest_m = new_rest;
        rope.cells[j].rest_rate = 0.0;
        for &at in &nodes[1..nodes.len() - 1] {
            // These unpinned mesh nodes carried only rope mass. All their
            // shares have now moved, including the last rounding residual.
            self.slots[at.body.slot].body.as_mut().unwrap().rope_mass_kg = 0.0;
            self.remove_body(at.body)
                .ok_or(StepError::UnresolvedRopePassage)?;
        }
        // After a bare exit the departing strand no longer contributes any
        // inertia to the eye. Its old nodal total and the departing cell
        // shares have each accumulated rounding during guide passage. Their
        // difference can be slightly negative even when the eye is empty.
        // Read the remaining mass (kg) from the accepted mesh, including any
        // other rope attached to this body. This scan runs only on release.
        let remaining = seat_normal
            .is_none()
            .then(|| self.attached_rope_mass(guide));
        if let Some(kg) = remaining {
            self.trial[guide_slot].mass_change_kg =
                kg - self.body(guide.body).unwrap().rope_mass_kg;
        }
        self.mix_transferred_mass(0.0)?;
        self.accept_bodies(true);
        if let Some(kg) = remaining {
            // Store even a tiny surviving share exactly as summed from the
            // cells. Subtracting and adding the old total could round it away.
            self.slots[guide_slot].body.as_mut().unwrap().rope_mass_kg = kg;
        }
        if let Some(normal) = seat_normal {
            let old = &mut self.ropes[tail.0];
            old.nodes = vec![nodes[0], *nodes.last().unwrap()];
            old.cells.push(RopeCell::default());
            old.sections.push(Vec::new());
            old.start_strains.push(stretch - 1.0);
            let feed = &mut self.rope_paths[hit.path.0].passage[i];
            let length = cells.iter().map(|c| c.rest_m).sum::<f64>();
            feed.paid_through_m += if start { length } else { -length };
            self.seats.push(EndSeat {
                hit,
                tip,
                guide,
                normal,
            });
        }
        // A prescribed tip can seat against a moving draw. Reverse the pair
        // so the moving member takes the position correction in that case.
        let swap = seat_normal.is_some() && self.body(tip.body).unwrap().mass_kg.is_none();
        let (tip, guide) = if swap { (guide, tip) } else { (tip, guide) };
        let (tip_slot, guide_slot) = (tip.body.slot, guide.body.slot);
        let draw = self.body(guide.body).unwrap();
        let eye = draw.centre;
        let (guide_velocity, guide_mass) = (draw.centre.velocity_m_s, draw.mass_kg);
        let end = self.slots[tip_slot].body.as_mut().unwrap();
        if let Some(m) = end.mass_kg {
            end.centre.position_m = eye.position_m;
            let relative = end.centre.velocity_m_s - guide_velocity;
            // Tied and blocked ends join the simultaneous unilateral solve
            // after all arrivals at this instant. A grazing bare tip is free.
            if seat_normal.is_some() {
                return Ok(());
            }
            let change = direction * (stretch * hit.outward_speed_m_s) - relative;
            // J = reduced mass times the required change in relative velocity.
            let reduced = guide_mass.map_or(m, |g| m.min(g) / (1.0 + m.min(g) / m.max(g)));
            let impulse = change * reduced;
            end.centre.velocity_m_s = end.centre.velocity_m_s + impulse / m;
            end.constraint_impulse_n_s = end.constraint_impulse_n_s + impulse;
            let draw = self.slots[guide_slot].body.as_mut().unwrap();
            draw.constraint_impulse_n_s = draw.constraint_impulse_n_s - impulse;
            if let Some(g) = guide_mass {
                draw.centre.velocity_m_s = draw.centre.velocity_m_s - impulse / g;
            }
        } else if (end.centre.position_m - eye.position_m).max_abs_component()
            > 32.0 * f64::EPSILON * new_rest.max(eye.position_m.max_abs_component())
        {
            return Err(StepError::UnresolvedRopePassage);
        }
        Ok(())
    }

    fn attached_rope_mass(&self, at: Attachment) -> f64 {
        let mut kg = 0.0;
        for rope in &self.ropes {
            for (pair, cell) in rope.nodes.windows(2).zip(&rope.cells) {
                for (point, share) in pair.iter().zip(cell.kg) {
                    if point.body == at.body {
                        kg += share;
                    }
                }
            }
        }
        kg
    }

    /// Predict the first arrival of each tail for a step of `dt_s` seconds,
    /// sorted earliest first. Simultaneous hits are retained in route order.
    /// Only the outermost guide can receive each end, even on a long route.
    ///
    /// Uses the accepted tensions and explicit guide drift. At a very short
    /// adaptive terminal piece the world instead resolves feed with its loads.
    /// The forecast reads the current state without advancing time or changing
    /// clip membership. Later predictions are conditional on that same route.
    /// Shortening a frictionless step also changes its initial velocity kick.
    pub fn predict_rope_end_arrivals(&self, dt_s: f64) -> Result<Vec<RopeEndArrival>, StepError> {
        self.explicit_end_arrivals(dt_s, |_, _| false)
    }

    pub(super) fn explicit_end_arrivals(
        &self,
        dt_s: f64,
        implicit: impl Fn(usize, usize) -> bool,
    ) -> Result<Vec<RopeEndArrival>, StepError> {
        if !dt_s.is_finite() || dt_s < 0.0 {
            return Err(StepError::InvalidDuration);
        }
        let mut hits = Vec::new();
        if dt_s == 0.0 {
            return Ok(hits);
        }
        for (p, path) in self.rope_paths.iter().enumerate() {
            let Some(last) = path.passage.len().checked_sub(1) else {
                continue;
            };
            let travel = |i| {
                if implicit(p, i) {
                    Ok(GuideTravel::default())
                } else {
                    self.next_passage(p, i, dt_s).map(|s| s.travel)
                }
            };
            let first = travel(0)?;
            let final_travel = if last == 0 { first } else { travel(last)? };
            for (end, travel) in [(PathEnd::Start, first), (PathEnd::Finish, final_travel)] {
                if let Some(hit) = self.tail_arrival(RopePathId(p), end, travel, dt_s)? {
                    hits.push(hit);
                }
            }
        }
        hits.sort_by(|a, b| a.offset_s.total_cmp(&b.offset_s));
        Ok(hits)
    }

    pub(super) fn tail_arrival(
        &self,
        path: RopePathId,
        end: PathEnd,
        travel: GuideTravel,
        h: f64,
    ) -> Result<Option<RopeEndArrival>, StepError> {
        let route = &self.rope_paths[path.0];
        let last = route.passage.len() - 1;
        // Positive feed drains the first span and fills the last one.
        let (guide_index, span, kind, sign) = match end {
            PathEnd::Start => (0, route.spans[0], route.ends[0], 1.0),
            PathEnd::Finish => (last, route.spans[last + 1], route.ends[1], -1.0),
        };
        let rope = &self.ropes[span.0];
        let nearest = if sign > 0.0 {
            rope.cells.last()
        } else {
            rope.cells.first()
        }
        .unwrap();
        let reach = travel.withdrawal(sign);
        if nearest.rest_m == 0.0 || reach < nearest.rest_m {
            return Ok(None); // most steps do not even empty the guide-side element
        }
        let tail_m: f64 = rope.cells.iter().map(|cell| cell.rest_m).sum();
        if reach < tail_m {
            return Ok(None);
        }
        // An intermediate attachment fixes a material coordinate just as in
        // the passage remesher. The guide cannot draw the tail through it.
        let nodes = rope.nodes();
        if nodes[1..nodes.len() - 1]
            .iter()
            .any(|&at| self.pinned_to_material(at))
        {
            return Ok(None);
        }
        let Some((offset_s, outward_speed_m_s)) = travel.arrival(sign, tail_m, h) else {
            return Ok(None);
        };
        if !offset_s.is_finite() || !outward_speed_m_s.is_finite() {
            return Err(StepError::UnresolvedRopePassage);
        }
        Ok(Some(RopeEndArrival {
            path,
            end,
            kind,
            guide_index,
            guide: self.ropes[route.spans[guide_index + 1].0].nodes[0],
            clears_guide: kind == RopeEndKind::Bare && outward_speed_m_s > 0.0,
            offset_s,
            outward_speed_m_s,
        }))
    }
}
