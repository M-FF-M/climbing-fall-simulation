//! Couple an isolated, depleted terminal span to the ordinary world step.
//! Other pieces keep their existing forces, guide equations and stability checks.
use super::guide_friction::{GuideStep, GuideTravel};
use super::{
    Attachment, GuideMesh, PathEnd, RopeEndArrival, RopeId, RopePathId, StepError, TerminalKick,
    World,
};
use crate::vec3::Vec3;

#[derive(Clone, Copy)]
pub(super) struct TerminalSite {
    pub path: RopePathId,
    pub guide: usize,
    pub rope: RopeId,
    end: PathEnd,
    sign: f64,               // withdrawal in route coordinates
    points: [Attachment; 2], // tip, eye
}

pub(super) struct TerminalLeg {
    pub site: TerminalSite,
    pub kick: TerminalKick,
    pub passage: GuideStep,
    pub arrival: Option<RopeEndArrival>,
}

impl TerminalLeg {
    /// Rope assembly expects the force on its first node in traversal order.
    pub fn first_node_force(&self) -> Vec3 {
        self.kick.impulse_on_tip_n_s / (self.site.sign * self.kick.duration_s)
    }
}

impl World {
    /// At the existing one-percent short-piece threshold a lone terminal
    /// piece has no interior node available for a forced merge. A shared
    /// moving endpoint would couple two implicit solves; leave that group
    /// to the ordinary refined solver, irrespective of route ordering.
    pub(super) fn terminal_sites(&self) -> Vec<TerminalSite> {
        let mut sites = Vec::new();
        for (p, path) in self.rope_paths.iter().enumerate() {
            if path.mesh != GuideMesh::Adaptive || path.passage.is_empty() {
                continue;
            }
            let last = path.passage.len();
            for (end, s, guide, side) in [
                (PathEnd::Start, 0, 0, 0),
                (PathEnd::Finish, last, last - 1, 1),
            ] {
                let id = path.spans[s];
                let rope = &self.ropes[id.0];
                let neighbour = path.spans[guide + 1 - side];
                if rope.cells.len() == 1
                    && rope.cells[0].rest_m > 0.0
                    && rope.cells[0].rest_m <= super::stability::SHORT_FRACTION * rope.piece_rest_m
                    && !rope.draining
                    && !self.ropes[neighbour.0].draining
                {
                    sites.push(TerminalSite {
                        path: RopePathId(p),
                        guide,
                        rope: id,
                        end,
                        sign: if side == 0 { 1.0 } else { -1.0 },
                        points: [rope.nodes[side], rope.nodes[1 - side]],
                    });
                }
            }
        }
        if sites.len() < 2 {
            return sites;
        }
        sites
            .iter()
            .copied()
            .filter(|a| {
                !sites.iter().any(|b| {
                    a.rope != b.rope
                        && ((a.path == b.path && a.guide == b.guide)
                            || a.points.iter().any(|at| {
                                b.points.contains(at)
                                    && self.body(at.body).unwrap().mass_kg.is_some()
                            }))
                })
            })
            .collect()
    }

    /// Assemble the other smooth loads directly. Subtracting a very large
    /// explicit dashpot load from the total could erase the small residual.
    /// The caller's held inputs give external force (N) and support chord
    /// velocity (m/s). The ordinary constraint solve follows the smooth kick.
    pub(super) fn terminal_legs(
        &mut self,
        sites: &[TerminalSite],
        h: f64,
        gravity: Vec3,
        input: &impl Fn(Attachment) -> (Vec3, Vec3),
    ) -> Result<Vec<TerminalLeg>, StepError> {
        if sites.is_empty() {
            return Ok(Vec::new());
        }
        self.assemble_smooth(h, gravity, |id| {
            sites.iter().any(|s| s.rope == id).then_some(Vec3::ZERO)
        })?;
        let mut legs = Vec::with_capacity(sites.len());
        for &site in sites {
            let [tip, eye] = site.points.map(|at| {
                let body = self.body(at.body).unwrap();
                let (load, prescribed) = input(at);
                match body.mass_kg {
                    Some(m) => ((self.trial[at.body.slot].force_n + load) / m, Vec3::ZERO),
                    None => (Vec3::ZERO, prescribed - body.centre.velocity_m_s),
                }
            });
            let trial = |h| {
                let kick =
                    self.terminal_kick(site.path, site.end, h, eye.0 - tip.0, eye.1 - tip.1)?;
                self.terminal_leg(site, kick)
            };
            let mut leg = trial(h)?;
            if leg.arrival.is_some() {
                // Changing the duration changes the implicit force and feed.
                // Bracket the first exhaustion on this one-direction leg in
                // time, recomputing the kick at every probe. Keep the upper
                // trial so a subsequent solve at that duration detects the hit.
                let (mut lo, mut hi) = (0.0_f64, leg.kick.duration_s);
                while lo.next_up() < hi {
                    let mid = lo.midpoint(hi);
                    let candidate = trial(mid)?;
                    if candidate.arrival.is_some() {
                        hi = candidate.kick.duration_s;
                        leg = candidate;
                    } else {
                        lo = mid;
                    }
                }
            }
            legs.push(leg);
        }
        Ok(legs)
    }

    /// One monotone leg can exhaust only its donor. The same eye may serve
    /// both ends on a two-span route. Respect marked interior attachments on
    /// the donor exactly as for ordinary guide travel.
    fn terminal_leg(
        &self,
        site: TerminalSite,
        kick: TerminalKick,
    ) -> Result<TerminalLeg, StepError> {
        let route = &self.rope_paths[site.path.0];
        let mut end = route.passage[site.guide];
        let speed = site.sign * kick.outward_speed_m_s;
        let travel_m = site.sign * kick.outward_travel_m;
        let travel = GuideTravel::single_leg(end.speed_m_s, speed, travel_m, kick.duration_s);
        end.speed_m_s = speed;
        end.paid_through_m += travel_m;
        end.friction_loss_j += kick.friction_loss_j;
        if !end.paid_through_m.is_finite() || !end.friction_loss_j.is_finite() {
            return Err(StepError::UnresolvedRopePassage);
        }
        let donor = if travel_m >= 0.0 {
            PathEnd::Start
        } else {
            PathEnd::Finish
        };
        let mut arrival = None;
        if donor == site.end || route.passage.len() == 1 {
            arrival = self.tail_arrival(site.path, donor, travel, kick.duration_s)?;
            if let Some(hit) = &mut arrival {
                // The time/bracket is defined by a fresh kick, so the final
                // speed is the one at the end of this trial. At a grazing
                // zero-speed arrival a bare tip can stay threaded.
                hit.offset_s = kick.duration_s;
                hit.outward_speed_m_s = speed.abs();
                hit.clears_guide = hit.kind == super::RopeEndKind::Bare && speed != 0.0;
            }
        }
        Ok(TerminalLeg {
            site,
            kick,
            passage: GuideStep { end, travel },
            arrival,
        })
    }

    /// Use exactly the guide trial selected by the interval scheduler.
    pub(super) fn interval_passage(
        &self,
        p: usize,
        i: usize,
        h: f64,
        legs: &[TerminalLeg],
    ) -> Result<GuideStep, StepError> {
        if let Some(leg) = legs
            .iter()
            .find(|l| l.site.path.0 == p && l.site.guide == i)
        {
            if leg.arrival.is_some() {
                // The final parcel remains on the donor through the smooth
                // kick. apply_end_arrival transfers its exact remaining
                // length, mass and memory once, after the constraints.
                let mut end = self.rope_paths[p].passage[i];
                end.speed_m_s = 0.0;
                end.friction_loss_j = leg.passage.end.friction_loss_j;
                return Ok(GuideStep {
                    end,
                    travel: GuideTravel::default(),
                });
            }
            Ok(leg.passage)
        } else {
            self.next_passage(p, i, h)
        }
    }
}
