//! Material intervals in traversal order inside a spatial rope element.
//! Their common geometric strain follows from the element's linear shape.

use super::{RopeId, StepError, axial::Material};

/// Largest difference in dimensionless internal strain for ordinary pooling.
pub(super) const MAX_STRAIN_DIFFERENCE: f64 = 0.01;

/// A contiguous section of unloaded rope. Its original mesh label and axial
/// coefficients follow the material even when it passes into another span.
#[derive(Clone)]
pub struct MaterialSection {
    /// Original span and piece index, or `None` after mixing different origins.
    pub origin: Option<(RopeId, usize)>,
    /// Unloaded length of this portion in metres.
    pub rest_length_m: f64,
    pub(super) axial: Material,
    pub(super) kg: [f64; 2],
}

impl MaterialSection {
    /// Replace the inputs by one state. Weight strain by unloaded metres to
    /// preserve total internal extension. Choose the branch covering more
    /// material, with softened winning ties. The old distribution is lost.
    pub(super) fn representative<'a>(
        mut parts: impl Iterator<Item = &'a Self>,
    ) -> Result<Self, StepError> {
        let first = parts.next().ok_or(StepError::InvalidRopeMerge)?;
        let mut out = first.clone();
        let mut z = first.history().retarded_strain();
        let mut lengths = [0.0; 2];
        lengths[usize::from(first.history().is_softened())] = first.rest_length_m;
        for s in parts {
            if !first.axial.same_law(&s.axial) {
                return Err(StepError::IncompatibleRopeMaterial);
            }
            let r = out.rest_length_m + s.rest_length_m;
            let other = s.history().retarded_strain();
            if z != other {
                z = (out.rest_length_m / r) * z + (s.rest_length_m / r) * other;
            }
            let branch = usize::from(s.history().is_softened());
            lengths[branch] += s.rest_length_m;
            if out.origin != s.origin {
                out.origin = None;
            }
            out.rest_length_m = r;
            for (end, share) in out.kg.iter_mut().zip(s.kg) {
                *end += share;
            }
        }
        if !z.is_finite()
            || !(out.rest_length_m > 0.0 && out.rest_length_m.is_finite())
            || !out.mass_kg().is_finite()
        {
            return Err(StepError::InvalidRopeMerge);
        }
        out.set_joined_history(z, lengths[1] >= lengths[0]);
        Ok(out)
    }

    /// Mass in kg, including the shares carried on both spatial nodes.
    pub fn mass_kg(&self) -> f64 {
        self.kg[0] + self.kg[1]
    }

    /// Split at an interior material coordinate. Both portions retain their history.
    pub(super) fn cut(&mut self, length: f64) -> Self {
        let fraction = length / self.rest_length_m;
        let mut cut = self.clone();
        cut.rest_length_m = length;
        for (m, out) in self.kg.iter_mut().zip(&mut cut.kg) {
            *out = *m * fraction;
            *m -= *out;
        }
        self.rest_length_m -= length;
        cut
    }
}

/// Virtual work at uniform element strain gives the unloaded-length-weighted
/// mean axial force (N). A homogeneous piece recovers its original force exactly.
pub(super) fn force_n(sections: &[MaterialSection], rest_m: f64, strain: f64) -> f64 {
    if let [only] = sections {
        return only.force_n(strain);
    }
    sections
        .iter()
        .map(|s| (s.rest_length_m / rest_m) * s.force_n(strain))
        .sum()
}

/// Withdraw up to the requested unloaded metres from the end at the guide.
/// A cut copies intensive quantities and divides length and nodal mass shares.
pub(super) fn withdraw(
    sections: &mut Vec<MaterialSection>,
    front: bool,
    requested: f64,
) -> Result<MaterialSection, StepError> {
    if sections.is_empty() {
        return Err(StepError::UnresolvedRopePassage);
    }
    let i = if front { 0 } else { sections.len() - 1 };
    let s = &mut sections[i];
    if requested >= s.rest_length_m {
        return Ok(sections.remove(i));
    }
    Ok(s.cut(requested))
}

/// Put the arriving section against the guide. Coarsen only contiguous
/// portions of one original piece on the same softening branch. Pool similar
/// unlabelled parcels from a merged donor to avoid one entry per step of slip.
/// Weight by unloaded length to preserve internal extension in metres.
pub(super) fn deposit(sections: &mut Vec<MaterialSection>, front: bool, incoming: MaterialSection) {
    let neighbor = if front {
        sections.first_mut()
    } else {
        sections.last_mut()
    };
    if let Some(s) = neighbor
        && s.origin == incoming.origin
        && (s.origin.is_some()
            || (s.axial.same_law(&incoming.axial)
                && (s.history().retarded_strain() - incoming.history().retarded_strain()).abs()
                    <= MAX_STRAIN_DIFFERENCE))
        && s.history().is_softened() == incoming.history().is_softened()
    {
        let total = s.rest_length_m + incoming.rest_length_m;
        let weight = incoming.rest_length_m / total;
        let z = s.history().retarded_strain();
        let other = incoming.history().retarded_strain();
        if z != other {
            let mean = (s.rest_length_m / total) * z + weight * other;
            s.set_joined_history(mean, s.history().is_softened());
        }
        s.rest_length_m = total;
        for (m, add) in s.kg.iter_mut().zip(incoming.kg) {
            *m += add;
        }
    } else if front {
        sections.insert(0, incoming);
    } else {
        sections.push(incoming);
    }
}
