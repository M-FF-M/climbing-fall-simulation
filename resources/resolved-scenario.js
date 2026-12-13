/**
 * Export a JavaScript release mesh in rope order for either Rust host. A
 * material segment can pass through an eye, so its spring states supply the
 * actual piece lengths on either side. Re-dividing the span uniformly would
 * move the rope joints and change the first forces.
 *
 * The archive recorder can also supply a bare tip whose mass it has already
 * transferred from the last rope joint. All positions are in metres.
 */
function resolvedRopeScenario(fall, input, run, {id = 'ui-fall', source, bareTip = false, fit} = {}) {
  const rope = fall.rope;
  if (rope.ropeModel !== 'sls')
    throw new Error('Choose signed SLS or the fitted power law to run a Rust simulation.');
  const finish = bareTip ? 'tip' : 'climber';
  const draws = rope.ropeSegments.flatMap(segment => segment.deflectionPoints);
  const ids = new Map([[fall.anchor, 'belayer'], [fall.climber, finish]]);
  draws.forEach((draw, i) => ids.set(draw, `draw-${i + 1}`));
  const state = body => ({position_m: body.pos.arr, velocity_m_s: body.velocity.arr});
  const bodies = [...ids].map(([body, id]) => ({
    id, motion: body.mass === 0 ? 'fixed' : 'moving', bare_mass_kg: body.mass, ...state(body)
  }));
  const guides = draws.map(draw => ({
    body: ids.get(draw), static_mu: draw.frictionCoefficient,
    kinetic_mu: draw.frictionCoefficient, initial_speed_m_s: 0
  }));
  const slings = fall.physicsWorld.capturedBodies.filter(b => b.name === 'sling');
  for (const [i, sling] of slings.entries()) {
    if (sling.bodies.at(-1) !== draws[i]) throw new Error('Unexpected sling attachment order.');
    guides[i].sling = {bolt_position_m: sling.bodies[0].pos.arr, length_m: sling.restLength};
  }

  const nodes = [{body: 'belayer'}];
  const pieces = [];
  let contour = 0;
  for (const [i, segment] of rope.ropeSegments.entries()) {
    const mass = bareTip && segment.bodyB === fall.climber ? segment.mass - fall.climber.mass : segment.mass;
    // JS assigns each terminal cell to its neighbouring rope joint. An
    // interior cell puts half its mass on each joint, including at a draw.
    const left = segment.bodyA === fall.anchor ? 0 : segment.bodyB === fall.climber ? mass : mass / 2;
    for (const [j, spring] of segment.springStates.entries()) {
      const last = j + 1 === segment.springStates.length;
      const endMass = [j === 0 ? left : 0, last ? mass - left : 0];
      if (endMass[0] + endMass[1] <= 0)
        throw new Error('A rope piece carries no mass in this setup. Increase the rope segment count for Rust.');
      pieces.push({source_segment: i, rest_length_m: spring.restLength, end_mass_kg: endMass});
      nodes.push(ids.has(spring.bodyB) ? {body: ids.get(spring.bodyB)} : state(spring.bodyB));
      contour += spring.bodyB.pos.minus(spring.bodyA.pos).norm();
    }
  }
  // The fit describes axial response. Use the E9 spatial bending and guide
  // bearing defaults independently of the three manufacturer ratings.
  const material = fit ? fittedRopeMaterial(fit.material) : {
    model: 'signed-sls', model_version: 1, compliance_per_N: rope.elasticityConstant,
    equilibrium_fraction: 0.6, relaxation_s: 0.1, initial_memory: 'equilibrated',
    flexural_rigidity_N_m2: 0
  };
  material.axial_damping_N_s = rope.internalDamping;
  material.transverse_damping_N_s = rope.dampingCoefficient;
  if (fit) source = {ratings: {...fit.ratings}, calibration: fit.calibrationVersion};
  const tether = fall.belayerTether;
  return {
    format: 'fall-scenario',
    version: input.settleSeconds ? 6 : tether ? 5 : fit ? 4 : bareTip ? 3 : input.drawSlings ? 2 : 1,
    id, source,
    run: input.settleSeconds ? {...run,settle_s:input.settleSeconds} : run,
    ...(tether ? {belayer_sling:{bolt_position_m:tether.bolt.pos.arr, length_m:tether.length}} : {}),
    gravity_m_s2: [0, -GRAVITY_OF_EARTH, 0],
    planes: fall.physicsWorld.barriers.map(p => ({id: p.name, normal: p.normal.arr, offset_m: p.shift})),
    bodies,
    rope: {
      ends: [{body: 'belayer', kind: 'tied'}, {body: finish, kind: bareTip ? 'bare' : 'tied'}],
      guides,
      material,
      mesh: {policy: 'adaptive', nominal_piece_m: rope.defaultSegmentLength, nodes, pieces},
      density_kg_m: input.ropeSettings.weightPerMeter, rest_length_m: rope.restLength,
      // Contact projection can shorten the release contour. Retain the form
      // value when the two descriptions differ only by floating-point noise.
      slack_m: Math.abs(rope.restLength - contour - input.slack) < 1e-12 ? input.slack : rope.restLength - contour,
      guide_contact_length_m: fit ? 0.02 : null
    }
  };
}

/** Copy the Phase C coefficients in SI units without rounding for display. */
function fittedRopeMaterial(m) {
  return {
    model: 'fitted-power-law', model_version: 1, initial_memory: 'recovered',
    K_N: m.forceScaleN, p: m.exponent, Kr0_N: m.initialStiffnessN, Kr1_N: m.softenedStiffnessN,
    tau_s: m.recoveryTimeS, b_s: m.shorteningFactorS, flexural_rigidity_N_m2: 0.0004
  };
}
