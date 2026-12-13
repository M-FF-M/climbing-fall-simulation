
// This script does not assume anything about the direction of gravity
// other parts of the code assume that gravity pulls along the negative y-axis

/**
 * @typedef {Object} BodySample current point mass measurements
 * @property {'point mass'} type
 * @property {number} id
 * @property {string} name
 * @property {number[]} position coordinates in meters
 * @property {{current: number}} forces force magnitude in newtons
 * @property {{kinetic: number, potential: number}} energy energies in joules
 * @property {{current: number}} speed speed in meters per second
 */

/**
 * @typedef {Object} RopeSample current rope measurements
 * @property {'rope'} type
 * @property {number} id
 * @property {string} name
 * @property {number[][]} segmentPositions ordered path through joints and deflections, in meters
 * @property {number} elongation current length minus rest length, in meters
 * @property {{current: number, climberStretching: number, belayerStretching: number}} forces
 *           rest-length-weighted tension and both end-segment tensions, in newtons
 * @property {{kinetic: number, potential: number, elastic: number}} energy energies in joules
 */

/** Object for storing globally used physics variables */
const PHYSICS_GLOBALS = {
  /** @type {boolean} whether to display warnings when rope segments are too short compared to how far they move in a single simulation frame */
  warningsShortRopeSegments: true,
  /** @type {number} constant which is used for comparisons against zero */
  EPS: 1e-10,
  /** @type {number} counter used for generating unique body ids */
  idCounter: 0
};

/**
 * A class intended for modelling climbing ropes
 */
class Rope {
  /**
   * Create a new climbing rope
   * @param {number} [length=5] the length of the rope in meters
   * @param {number} [segments=1] the number of rope segments to use for modelling the rope
   * @param {Body} [end1] the body attached to one end / the belayer's end of the rope (default is a body in the origin which is fixed, i.e., which cannot move)
   * @param {Body} [end2] the body attached to the other end / the climber's end of the rope (default is a point mass of 70 kg, hanging straight below the other, fixed rope end (in y-direction))
   * @param {{elasticityConstant?: number, weightPerMeter?: number, ropeModel?: 'linear'|'sls', bendDamping?: number, stretchDamping?: number}} [settings] additional rope settings
   * @param {Body[]} [deflectionPoints] an arbitrary number of deflection points (carabiners) through which the rope should pass.
   *                                    The rope passes through the deflection points in the order in which they are given, starting from end1 of the rope.
   */
  constructor(length = 5, segments = 1, end1 = new Body(0, 0, 0, 0, 'anchor'), end2 = new Body(0, -length, 0, 70, 'climber'), settings = {}, ...deflectionPoints) {
    /** @type {number} unique body id */
    this.id = PHYSICS_GLOBALS.idCounter;
    PHYSICS_GLOBALS.idCounter++;

    const ropeElasticityConst = (settings.hasOwnProperty('elasticityConstant') && (typeof settings['elasticityConstant'] === 'number'))
      ? settings['elasticityConstant'] : 0.079e-3; // 0.079e-3 1/N elasticity constant of typical climbing rope
    const weightPerMeter = (settings.hasOwnProperty('weightPerMeter') && (typeof settings['weightPerMeter'] === 'number'))
      ? settings['weightPerMeter'] : 0.062; // 62 g per meter of rope weight of typical climbing rope
    const ropeModel = (settings.hasOwnProperty('ropeModel') && (typeof settings['ropeModel'] === 'string'))
      ? settings['ropeModel'] : 'linear'; // default rope model: linear spring
    const bendDamping = (settings.hasOwnProperty('bendDamping') && (typeof settings['bendDamping'] === 'number'))
      ? settings['bendDamping'] : 0.02; // damping for oscillations orthogonal to the rope
    const stretchDamping = (settings.hasOwnProperty('stretchDamping') && (typeof settings['stretchDamping'] === 'number'))
      ? settings['stretchDamping'] : 0.1; // damping for internal friction

    /** @type {string} a name for the body */
    this.name = 'rope';
    /** @type {number} the length of the unstretched rope in meters */
    this.restLength = length;
    /** @type {number} the weight of the entire rope in kilograms */
    this.mass = length * weightPerMeter;
    /** @type {number} the elasticity constant of the rope in 1/Newton */
    this.elasticityConstant = ropeElasticityConst;
    /** @type {number} the length of an unstretched standard rope segment in meters */
    this.segmentLength = length / segments;
    /** @type {number} required minimal rope segment length in meters */
    this.minSegmentLength = this.segmentLength * 0.01;
    /** @type {number} required maximal rope segment length in meters */
    this.maxSegmentLength = this.segmentLength * 1.1;
    /** @type {number} default rope segment length in meters */
    this.defaultSegmentLength = this.segmentLength;
    /** @type {'linear'|'sls'} the rope model which is used (linear spring or standard linear solid model) */
    this.ropeModel = ropeModel;
    /** @type {number} damping coefficient for oscillations orthogonal to the rope, no direct physical background */
    this.dampingCoefficient = bendDamping; // damping for oscillations orthogonal to the rope
    /** @type {number} damping coefficient for internal friction, no direct physical background */
    this.internalDamping = stretchDamping; // damping for internal friction

    const deflPts = [end1, ...deflectionPoints, end2];
    let cumLen = 0;
    const lenArr = []; // contains the cumulative rope lengths up to the respective deflection points
    for (let i = 1; i < deflPts.length; i++) {
      const len = deflPts[i].pos.minus(deflPts[i-1].pos).norm();
      cumLen += len;
      lenArr.push(cumLen);
    }
    /** @type {number} the current length of the rope (potentially stretched) in meters */
    this.currentLength = cumLen;

    const currentStretchingFactor = this.currentLength / this.restLength;
    const segmentMass = this.mass / segments;
    /** @type {RopeSegment[]} an array containing all the rope segments which are part of the rope */
    this.ropeSegments = [];
    /** @type {Body[]} an array containing all the bodies at the end of all of the rope segments */
    this.bodies = [end1]; // every rope segment is basically a spring connecting two bodies
    let lenArrIdx = 0;
    for (let i = 1; i <= segments; i++) {
      const dPoints = [], dPointPos = [], dPointSpeed = [];
      const partialRopeLen = i * (this.currentLength / segments); // length of first i segments
      let prevPartRopeLen = (i-1) * (this.currentLength / segments); // length of first (i-1) segments
      // insert all deflection points which lie within the current rope segment into the dPoints array
      while (lenArrIdx < deflectionPoints.length && (partialRopeLen + ((i == segments) ? PHYSICS_GLOBALS.EPS : 0)) > lenArr[lenArrIdx]) {
        dPoints.push(deflectionPoints[lenArrIdx]);
        dPointPos.push((lenArr[lenArrIdx] - prevPartRopeLen) / currentStretchingFactor); // rest length from previous up to the given deflection point
        dPointSpeed.push(0);
        prevPartRopeLen = lenArr[lenArrIdx];
        lenArrIdx++;
      }
      dPointPos.push((partialRopeLen - prevPartRopeLen) / currentStretchingFactor); // insert rest length from last deflection point up to end of rope segment
      if (i < segments) {
        const dSegLen = lenArr[lenArrIdx] - (lenArrIdx == 0 ? 0 : lenArr[lenArrIdx-1]); // length of the section from the last to the next deflection point
        const dSegFac = (partialRopeLen - (lenArrIdx == 0 ? 0 : lenArr[lenArrIdx-1])) / dSegLen; // fraction of that section at which the end of the current rope segment should lie
        // create new body at the end of the current deflection point
        this.bodies.push(new Body(...deflPts[lenArrIdx].pos.times(1 - dSegFac).plus(deflPts[lenArrIdx+1].pos.times(dSegFac)).arr,
          segmentMass * (1 + ((i == 1) ? 0.5 : 0) + ((i == segments-1) ? 0.5 : 0)), 'rope joint')); // body should have the mass of one rope segment; additional mass at beginning and end of rope because end1 and end2 bodies carry no rope mass
      } else { // this is the last segment => insert end2 as last body in the rope
        this.bodies.push(end2);
      }
      this.ropeSegments.push(new RopeSegment(
        this.bodies[i-1], this.bodies[i], segmentMass,
        this.defaultSegmentLength, this.minSegmentLength, this.maxSegmentLength, this.defaultSegmentLength,
        this.elasticityConstant, this.ropeModel, this.dampingCoefficient, this.internalDamping
      ));
      this.ropeSegments[i-1].springStates = []; // clear default entry from springStates array
      for (const dp of dPoints) this.ropeSegments[i-1].deflectionPoints.push(dp); // insert deflection points
      for (let k = 0; k < dPointPos.length; k++) {
        const endA = (k == 0) ? this.bodies[i-1] : dPoints[k-1];
        const endB = (k == dPointPos.length - 1) ? this.bodies[i] : dPoints[k];
        this.ropeSegments[i-1].springStates.push(this.ropeModel === 'linear' ? new LinearSpring(endA, endB, dPointPos[k], this.elasticityConstant) : linearSpringWithViscoelasticDamping(endA, endB, dPointPos[k], this.elasticityConstant));
      }
      for (const dp of dPointSpeed) this.ropeSegments[i-1].deflectionPointSlidingSpeeds.push(dp);
    }
    if (lenArrIdx != deflectionPoints.length || this.ropeSegments.length != segments)
      throw new Error(`not all deflection points included in rope (${lenArrIdx} of ${deflectionPoints.length}) or wrong number of segments (${this.ropeSegments.length} instead of ${segments})`);

    for (let i = 0; i < this.ropeSegments.length; i++) { // set previous/followingSegment, rope and indexInRope properties of rope segments
      if (i > 0) this.ropeSegments[i].previousSegment = this.ropeSegments[i-1];
      if (i+1 < this.ropeSegments.length) this.ropeSegments[i].followingSegment = this.ropeSegments[i+1];
      this.ropeSegments[i].rope = this;
      this.ropeSegments[i].indexInRope = i;
    }
    for (let i = 1; i+1 < this.bodies.length; i++) { // check body weights
      const newMass = ((i == 1) ? 1 : 0.5) * this.ropeSegments[i-1].mass + ((i+1 == this.bodies.length-1) ? 1 : 0.5) * this.ropeSegments[i].mass;
      if (Math.abs(this.bodies[i].mass - newMass) > PHYSICS_GLOBALS.EPS)
        console.warn(`Unexplainable rope body weight inconsistency at body ${i}: ${newMass} vs. ${this.bodies[i].mass}`);
      this.bodies[i].mass = newMass;
    }
    this.updateSegmentTopology(); // if deflection points are too close to an end of a rope segment, this function will merge them to avoid rope segments which are too short

    /** @type {number} the force in Newton which is required to stretch the rope to its current length */
    this.currentStretchingForce = (this.currentLength - this.restLength) / (this.restLength * this.elasticityConstant);
    /** @type {number} the elastic energy in Joule which is stored in the (stretched) rope */
    this.currentElasticEnergy = 0.5 * (this.currentLength - this.restLength) * (this.currentLength - this.restLength) / (this.restLength * this.elasticityConstant);
    /** @type {number} the force in Newton which is required to stretch the rope segment at the climber's end to its current length */
    this.currentClimberStretching = this.currentStretchingForce;
    /** @type {PhysicsWorld} the parent world of this rope */
    this.parentWorld = null;
  }

  /**
   * Remove a rope segment. Updates the rope segment indices, the followingSegment and previousSegment properties,
   * and removes the indicated segment from the ropeSegments array, as well as the corresponding bodies from the bodies array.
   * The two bodies attached to the removed segment are removed, and replaced by the body attached to the appropriate end
   * of one of the two neighboring segments which are now joined. This function does not modify bodyA and bodyB properties
   * of the rope segments. This has to be done separately (before calling this function)! This function does remove the deleted
   * bodies from the physics world, if the parentWorld property is set.
   * @param {number} idx the index of the rope segment to remove
   */
  removeRopeSegment(idx) {
    this.ropeSegments.splice(idx, 1);
    for (let i = idx; i < this.ropeSegments.length; i++)
      this.ropeSegments[i].indexInRope = i;
    if (idx > 0 && idx < this.ropeSegments.length) {
      this.ropeSegments[idx-1].followingSegment = this.ropeSegments[idx];
      this.ropeSegments[idx].previousSegment = this.ropeSegments[idx-1];
    } else {
      if (idx < this.ropeSegments.length) this.ropeSegments[idx].previousSegment = null;
      if (idx > 0) this.ropeSegments[idx-1].followingSegment = null;
    }
    const bodyToAdd = (idx < this.ropeSegments.length ? this.ropeSegments[idx].bodyA : this.ropeSegments[idx-1].bodyB);
    const deletedBodies = this.bodies.splice(idx, 2, bodyToAdd);
    for (const body of deletedBodies) {
      if (body === bodyToAdd) continue;
      if (body.parentWorld !== null && (typeof body.parentWorld === 'object'))
        body.parentWorld.removeBody(body);
    }
    if (this.parentWorld !== null && (typeof this.parentWorld === 'object'))
      this.parentWorld.addBodyIfNotPresent(bodyToAdd);
  }

  /**
   * Insert a rope segment. Updates the rope segment indices, the followingSegment and previousSegment properties,
   * and inserts the indicated segment into the ropeSegments array, as well as the corresponding bodies into the bodies array.
   * The body between the two segments which are now separated by the new segment is removed.
   * This function does not modify bodyA and bodyB properties of the rope segments. This has to be done separately
   * (before calling this function)! This function does not add the new segment or the bodies at its ends to the physics world.
   * @param {number} idx the index at which to insert the rope segment
   * @param {RopeSegment} ropeSeg the rope segment to insert
   */
  insertRopeSegment(idx, ropeSeg) {
    ropeSeg.rope = this;
    this.ropeSegments.splice(idx, 0, ropeSeg);
    for (let i = idx; i < this.ropeSegments.length; i++)
      this.ropeSegments[i].indexInRope = i;
    if (idx > 0) {
      this.ropeSegments[idx].previousSegment = this.ropeSegments[idx-1];
      this.ropeSegments[idx-1].followingSegment = this.ropeSegments[idx];
    }
    if (idx+1 < this.ropeSegments.length) {
      this.ropeSegments[idx].followingSegment = this.ropeSegments[idx+1];
      this.ropeSegments[idx+1].previousSegment = this.ropeSegments[idx];
    }
    this.bodies.splice(idx, 1, ropeSeg.bodyA, ropeSeg.bodyB);
  }

  /**
   * Apply gravity to the rope. Calls the applyGravity functions of the rope segments. Does not call applyGravity
   * for the deflection points.
   * @param {V} f the gravity acceleration vector in m / s^2
   * @param {boolean} [noGravityAtEnds=false] whether to exclude the rope end bodies from applying gravity (useful if they are dealt with separately)
   */
  applyGravity(f, noGravityAtEnds = false) {
    for (let i = 0; i < this.ropeSegments.length; i++) {
      this.ropeSegments[i].applyGravity(f, noGravityAtEnds);
    }
  }

  /**
   * Apply the rope forces, i.e., the spring forces, to all bodies which are part of the rope.
   * Calls the applyRopeForces functions of the rope segments, and updates the current length and elastic energy of the rope,
   * as well as the instantaneous tensions. Throws an error if the rope segments' rest length is not consistent with the rope rest length.
   */
  applyRopeForces() {
    this.currentLength = 0;
    this.currentElasticEnergy = 0;
    let checkRestLen = 0;
    let stretchingForceCalc = 0;
    for (let i = 0; i < this.ropeSegments.length; i++) {
      this.ropeSegments[i].applyRopeForces();
      this.currentLength += this.ropeSegments[i].currentLength;
      this.currentElasticEnergy += this.ropeSegments[i].currentElasticEnergy;
      checkRestLen += this.ropeSegments[i].restLength;
      stretchingForceCalc += this.ropeSegments[i].currentStretchingForce * this.ropeSegments[i].restLength;
    }
    this.currentClimberStretching = this.ropeSegments[this.ropeSegments.length-1].currentStretchingForce;
    this.currentStretchingForce = stretchingForceCalc / checkRestLen;
    if (Math.abs(checkRestLen - this.restLength) > PHYSICS_GLOBALS.EPS)
      throw new Error('The rest length of the rope segments is off!');
    this.parentWorld?.stepObserver?.ropeForces?.(
      this.id, this.currentStretchingForce, this.currentClimberStretching,
      this.ropeSegments[0].currentStretchingForce, (this.currentLength - this.restLength) / this.restLength
    );
  }

  /**
   * Step each rope segment, then update the rope topology by merging and splitting.
   * Deflection points are stepped separately by the world or by their slings.
   * @param {number} delta the length of the time step in seconds
   * @param {boolean} [clearForces=true] whether to clear all forces currently applied to the bodies
   * @param {boolean} [noTimeStepsForEnds=false] whether to exclude the rope end bodies from time stepping (useful if they are time-stepped separately)
   */
  timeStep(delta, clearForces = true, noTimeStepsForEnds = false) {
    for (let i = 0; i < this.ropeSegments.length; i++)
      this.ropeSegments[i].timeStep(delta, clearForces, noTimeStepsForEnds);
    this.updateSegmentTopology();
    this.parentWorld?.stepObserver?.ropeStep?.(this.id, this.bodies[this.bodies.length - 1].velocity.norm());
  }

  /**
   * Clear all forces currently applied to the bodies of this rope (not including deflection points)
   */
  clearForces() {
    for (let i = 0; i < this.ropeSegments.length; i++)
      this.ropeSegments[i].clearForces();
  }

  /**
   * Merge short rope parts before splitting long ones. Each operation returns
   * the index to continue from after inserting or removing segments.
   */
  updateSegmentTopology() {
    for (let i = 0; i < this.ropeSegments.length; i++)
      i = this.ropeSegments[i].mergeShortParts();
    for (let i = 0; i < this.ropeSegments.length; i++)
      i = this.ropeSegments[i].splitLongParts();
  }
  
  /**
   * The current kinetic energy of the entire rope (in Joule) without belayer or climber
   * @type {number}
   */
  get currentKineticEnergy() {
    let energy = 0;
    for (let i = 0; i < this.bodies.length; i++) {
      if ((i == 0 || i == this.bodies.length - 1) && this.bodies[i].mass >= 1.2 * this.ropeSegments[i == 0 ? i : i-1].mass)
        continue; // ignore large masses at rope ends (they do not really belong to the rope)
      energy += this.bodies[i].currentKineticEnergy;
    }
    return energy;
  }

  /**
   * The current potential energy of the rope (in Joule) without belayer or climber; depends on the vector supplied to the applyGravity function
   * @type {number}
   */
  get currentPotentialEnergy() {
    let energy = 0;
    for (let i = 0; i < this.bodies.length; i++) {
      if ((i == 0 || i == this.bodies.length - 1) && this.bodies[i].mass >= 1.2 * this.ropeSegments[i == 0 ? i : i-1].mass)
        continue; // ignore large masses at rope ends (they do not really belong to the rope)
      energy += this.bodies[i].currentPotentialEnergy;
    }
    return energy;
  }

  /**
   * Sample the current rope path and instantaneous measurements.
   * @return {RopeSample}
   */
  sample() {
    const segPos = [];
    for (let i = 0; i < this.ropeSegments.length; i++) {
      segPos.push(this.ropeSegments[i].bodyA.pos.arr);
      if (this.ropeSegments[i].deflectionPoints.length > 0) {
        for (const dPoint of this.ropeSegments[i].deflectionPoints)
          segPos.push(dPoint.pos.arr);
      }
      if (i == this.ropeSegments.length - 1)
        segPos.push(this.ropeSegments[i].bodyB.pos.arr);
    }
    return {
      type: 'rope',
      id: this.id,
      name: this.name,
      segmentPositions: segPos,
      elongation: this.currentLength - this.restLength,
      forces: {
        current: this.currentStretchingForce,
        climberStretching: this.currentClimberStretching,
        belayerStretching: this.ropeSegments[0].currentStretchingForce
      },
      energy: {
        kinetic: this.currentKineticEnergy,
        potential: this.currentPotentialEnergy,
        elastic: this.currentElasticEnergy
      }
    };
  }
}

/**
 * A single segment of a climbing rope - an extension of a simple linear spring
 */
class RopeSegment {
  /**
   * Create a new rope segment (which is an extension of a simple linear spring)
   * @param {Body} end1 the body at one end of the spring (the body closer to the belayer's end of the rope)
   * @param {Body} end2 the body at the other end of the spring (the body closer to the climber's end of the rope)
   * @param {number} mass the mass of the rope segment in kilograms
   * @param {number} restLength the (current) rest length of the rope segment in meters. Rope segments can be cut and
   *                            appended to one another, which might lead to changing rest lengths.
   * @param {number} minRLength the required minimal rest length of the (all) rope segment(s) in meters
   * @param {number} maxRLength the required maximal rest length of the (all) rope segment(s) in meters
   * @param {number} defaultRLength the default rest length of the (all) rope segment(s) in meters
   * @param {number} elasticityConstant the elasticity constant of the rope in 1/Newton
   * @param {'linear'|'sls'} ropeModel the physical model used for this rope (linear spring or standard linear solid model)
   * @param {number} dampingCoefficient damping coefficient for oscillations orthogonal to the rope, no direct physical background
   * @param {number} internalDamping damping coefficient for internal friction, no direct physical background
   */
  constructor(end1, end2, mass, restLength, minRLength, maxRLength, defaultRLength, elasticityConstant, ropeModel, dampingCoefficient, internalDamping) {
    /** @type {number} unique body id */
    this.id = PHYSICS_GLOBALS.idCounter;
    PHYSICS_GLOBALS.idCounter++;
    /** @type {Body} the body at one end of the segment/spring (the body closer to the belayer's end of the rope) */
    this.bodyA = end1;
    /** @type {Body} the body at the other end of the segment/spring (the body closer to the climber's end of the rope) */
    this.bodyB = end2;
    /** @type {number} the mass of the rope segment in kilograms */
    this.mass = mass;
    /** @type {number} the current length of the (potentially stretched) rope segment in meters */
    this.currentLength = this.bodyB.pos.minus(this.bodyA.pos).norm();
    /** @type {number} the rest length of the rope segment in meters */
    this.restLength = restLength;
    /** @type {number} the required minimal rest length of the (all) rope segment(s) in meters */
    this.minRestLength = minRLength;
    /** @type {number} the required maximal rest length of the (all) rope segment(s) in meters */
    this.maxRestLength = maxRLength;
    /** @type {number} the default rest length of the (all) rope segment(s) in meters */
    this.defaultRestLength = defaultRLength;
    /** @type {number} the elasticity constant of the rope in 1/Newton */
    this.elasticityConstant = elasticityConstant;
    /** @type {'linear'|'sls'} the physical model used for this rope (linear spring or standard linear solid model) */
    this.ropeModel = ropeModel;
    /** @type {number} damping coefficient for oscillations orthogonal to the rope, no direct physical background */
    this.dampingCoefficient = dampingCoefficient;
    /** @type {number} damping coefficient for internal friction, no direct physical background */
    this.internalDamping = internalDamping;

    /** @type {RopeSegment|null} the previous segment in the rope (closer to the belayer's end, null if this segment is at the end) */
    this.previousSegment = null; // 2nd rope segment attached to bodyA (null if bodyA is the end of the rope)
    /** @type {RopeSegment|null} the next segment in the rope (closer to the climber's end, null if this segment is at the end) */
    this.followingSegment = null; // 2nd rope segment attached to bodyB (null if bodyB is the end of the rope)
    /** @type {Rope} the parent rope object */
    this.rope = null; // parent rope object
    /** @type {number} the index in the parent rope object's ropeSegments array */
    this.indexInRope = -1; // index of rope segment within entire rope
    /** @type {Body[]} the deflection points (carabiners) through which this rope segment passes (in the order from bodyA to bodyB) */
    this.deflectionPoints = []; // simulates that the rope passes through carabiners (order: from bodyA to bodyB)
    /** @type {Spring[]} specifies the spring states between the deflection points */
    this.springStates = [this.ropeModel === 'linear' ? new LinearSpring(this.bodyA, this.bodyB, this.restLength, this.elasticityConstant) : linearSpringWithViscoelasticDamping(this.bodyA, this.bodyB, this.restLength, this.elasticityConstant)]; // state of springs between bodyA or previous deflection point and indexed deflection point
      // plus state of spring between last deflection point and bodyB
      // thus, this.springStates.length = this.deflectionPoints.length + 1
    /** @type {number[]} the speed in m/s at which the rope slides through the deflection points */
    this.deflectionPointSlidingSpeeds = []; // rope sliding speeds at deflection points (from bodyA to bodyB)
      // same length as this.deflectionPoints
    /** @type {number} the force in Newton which is required to stretch the rope segment to its current length */
    this.currentStretchingForce = 0;
    /** @type {number} the elastic energy in Joule which is stored in the (stretched) rope segment */
    this.currentElasticEnergy = 0;
    /** @type {PhysicsWorld} the parent world of this rope segment */
    this.parentWorld = null;
  }

  /**
   * Apply gravity to the rope segment. Calls the applyGravity function of bodyA, and also of bodyB if this is the last segment in the rope.
   * Does not call applyGravity for the deflection points.
   * @param {V} f the gravity acceleration vector in m / s^2
   * @param {boolean} [noGravityAtEnds=false] whether to exclude the rope (not rope segment!) end bodies from applying gravity (useful if they are dealt with separately)
   */
  applyGravity(f, noGravityAtEnds = false) {
    if (this.previousSegment !== null || !noGravityAtEnds)
      this.bodyA.applyGravity(f);
    if (this.followingSegment === null && !noGravityAtEnds)
      this.bodyB.applyGravity(f);
  }

  /**
   * Apply the rope forces, i.e., the spring forces, to the two bodies attached to this rope segment.
   * May throw errors or warnings if inconsistencies in the current system state are detected. For details, check the code.
   */
  applyRopeForces() {
    this.currentLength = 0; // current (stretched) length of the rope segment
    this.currentElasticEnergy = 0; // current elastic energy stored in the rope segment
    let len = 0; // temporary variable for calculating the current length of the rope segment
    /** @type {V[]} displacements along the rope from each point to the next */
    const spanDisplacements = [];
    /** @type {number[]} span tensions in newtons, used by the next sliding step */
    this.spanTensions = [];
    /** @type {number[]} angle in radians between the two spans at each deflection point */
    this.deflectionAngles = [];
    let startDiff = null;
    let startDiffLen = 0;
    let startTension = 0;
    let endDiff = null;
    let endDiffLen = 0;
    let endTension = 0;
    let currentRestLength = 0; // temporary variable for calculating and checking the current rest length of the rope segment
    let stretchingForceCalc = 0;
    for (let i = 0; i <= this.deflectionPoints.length; i++) {
      const spring = this.springStates[i];
      spring.updateTension();
      const diff = spring.diff;
      const diffLen = spring.currentLength;
      if (diffLen == 0) throw new Error(`zero actual length of part of rope segment no. ${this.indexInRope} with ${this.deflectionPoints.length} deflection point(s)`);
      len += diffLen; // calculate current (stretched) length of the rope segment
      spanDisplacements.push(diff);

      const restLen = spring.restLength; // rest length of the rope segment between the two deflection points
      if (restLen < 0) console.warn(`detected negative rest length of part of rope segment no. ${this.indexInRope} with ${this.deflectionPoints.length} deflection point(s)`);
      else if (restLen > 0 && restLen < this.minRestLength / 2 && PHYSICS_GLOBALS.warningsShortRopeSegments) console.warn(`detected small rest length ${restLen} of part of rope segment no. ${this.indexInRope} with ${this.deflectionPoints.length} deflection point(s)`);
      else if (restLen == 0) throw new Error(`zero rest length of part of rope segment no. ${this.indexInRope} with ${this.deflectionPoints.length} deflection point(s)`);
      currentRestLength += restLen; // calculate current rest length of the rope segment
      const tension = spring.tension; // tension (= stretching force) within the segment between the two deflection points
      this.currentElasticEnergy += spring.elasticEnergy; // stored elastic energy
      this.spanTensions.push(tension);
      stretchingForceCalc += tension * restLen;
      
      if (endDiff !== null) {
        // The previous span ends at the deflection point where this one begins.
        const cosine = diff.dot(endDiff) / (diffLen * endDiffLen);
        this.deflectionAngles.push(Math.acos(Math.min(1, Math.max(-1, cosine))));
      }

      if (startDiffLen == 0) {
        startDiff = diff;
        startDiffLen = diffLen;
        startTension = tension;
      }
      endDiff = diff;
      endDiffLen = diffLen;
      endTension = tension;
    }

    // apply rope forces to deflection points
    for (let i = 0; i < this.deflectionPoints.length; i++) {
      const diffA = spanDisplacements[i];
      const diffB = spanDisplacements[i + 1];
      if (diffA.normsq() > 0 && diffB.normsq() > 0) {
        const tensionA = this.spanTensions[i];
        const tensionB = this.spanTensions[i + 1];
        // force on deflection point is vector sum of tensions in neighboring intervals
        this.deflectionPoints[i].applyForce(diffA.normalize().times(-tensionA).plus(diffB.normalize().times(tensionB)));
      }
    }

    if (len == 0) throw new Error(`zero actual length of entire rope segment no. ${this.indexInRope} with ${this.deflectionPoints.length} deflection point(s)`);
    else if (currentRestLength < 0) console.warn(`detected negative rest length entire rope segment no. ${this.indexInRope} with ${this.deflectionPoints.length} deflection point(s)`);
    else if (currentRestLength > 0 && currentRestLength < this.minRestLength / 2 && PHYSICS_GLOBALS.warningsShortRopeSegments) console.warn(`detected small rest length ${currentRestLength} of entire rope segment no. ${this.indexInRope} with ${this.deflectionPoints.length} deflection point(s)`);
    else if (currentRestLength == 0) throw new Error(`zero rest length of entire rope segment no. ${this.indexInRope} with ${this.deflectionPoints.length} deflection point(s)`);
    this.currentLength = len;
    if (Math.abs(this.restLength - currentRestLength) > PHYSICS_GLOBALS.EPS) console.warn(`rope segment with changing rest length: ${this.restLength} to ${currentRestLength}`);
    this.restLength = currentRestLength;
    this.currentStretchingForce = stretchingForceCalc / currentRestLength; // update stretching force: average over segment tension, weighted by rest length

    const directionA = startDiff.times(1 / startDiffLen);
    const directionB = endDiff.times(1 / endDiffLen);
    this.bodyA.applyForce(directionA.times(startTension)); // bodyA is pulled in direction of (or pushed away from) first deflection point (or bodyB)
    this.bodyB.applyForce(directionB.times(-endTension)); // bodyB is pulled in direction of (or pushed away from) last deflection point (or bodyA)

    if (this.dampingCoefficient > 0 || this.internalDamping > 0) {
      const lengthChangeRateA = -this.bodyA.velocity.dot(directionA); // rate at which (stretched) rope segment length changes due to movement of bodyA
      const lengthChangeRateB = this.bodyB.velocity.dot(directionB); // rate at which (stretched) rope segment length changes due to movement of bodyB

      if (this.bodyA.mass > 0 && this.bodyB.mass > 0 && this.dampingCoefficient > 0) { // if both bodies can move (recall: mass 0 => fixed body), apply damping perpendicular to rope (prevent sharp corner from appearing, rope should curve smoothly)
        const relativeParallelA = directionA.times(lengthChangeRateA); // velocity component of bodyA in -directionA
        const relativeParallelB = directionB.times(lengthChangeRateB); // velocity component of bodyB in directionB
        const relativePerpA = this.bodyA.velocity.times(-1).minus(relativeParallelA); // (negative of) velocity component of bodyA perpendicular to rope
        const relativePerpB = this.bodyB.velocity.minus(relativeParallelB); // velocity component of bodyB perpendicular to rope
        const relativePerp = relativePerpA.plus(relativePerpB); // relative velocity of rope segment ends perpendicular to rope

        const dampingForce = relativePerp.times(this.dampingCoefficient / this.restLength); // damping should be proportional to damping coefficient, and damping should be stronger for shorter rope segments (less curvature in short rope segments)
        this.bodyA.applyForce(dampingForce); // align bodyA's movement (perpendicular component to rope) closer with bodyB's movement
        this.bodyB.applyForce(dampingForce.times(-1)); // align bodyB's movement (perpendicular component to rope) closer with bodyA's movement
      }
    
      const lengthChangeRate = lengthChangeRateA + lengthChangeRateB; // rate at which (stretched) rope segment length changes
      // damping along rope direction should be proportional to damping coefficient, and damping should be stronger for shorter rope segments (short rope segments are stiffer / their length is harder to change)
      this.bodyA.applyForce(directionA.times(lengthChangeRate * this.internalDamping / this.restLength)); // damping force opposed to, and proportional to, rope stretching rate, applied to bodyA
      this.bodyB.applyForce(directionB.times(-lengthChangeRate * this.internalDamping / this.restLength)); // damping force in opposed to, and proportional to, rope stretching rate, applied to bodyB
    }
  }

  /**
   * Execute a time step for this rope segment. Calls the timeStep function of bodyA, and also of bodyB if this is the last rope segment.
   * Calculates friction and sliding forces at the deflection points and updates the sliding speeds as well as the deflection point positions
   * (or rather, how the rest length is distributed between the deflection points). Does not call the timeStep functions of the
   * deflection points.
   * @param {number} delta the length of the time step in seconds
   * @param {boolean} [clearForces=true] whether to clear all forces currently applied to the bodies
   * @param {boolean} [noTimeStepsForEnds=false] whether to exclude the rope (not rope segment!) end bodies from time stepping (useful if they are time-stepped separately)
   */
  timeStep(delta, clearForces = true, noTimeStepsForEnds = false) {
    for (let i = 0; i < this.springStates.length; i++)
      this.springStates[i].timeStep(delta);
    for (let i = 0; i < this.deflectionPoints.length; i++) {
      const tensionLeft = this.spanTensions[i];
      const tensionRight = this.spanTensions[i + 1];
      const slidingForce = tensionRight - tensionLeft; // force pulling the rope over the deflection point from bodyA to bodyB
      // calculate the friction force, which is proportional to the normal force (the force pushing the rope against the carabiner)
      // for details, search for Capstan equation: https://en.wikipedia.org/wiki/Capstan_equation
      const frictionForce = (tensionLeft > 0 && tensionRight > 0)
        ? Math.min(tensionLeft, tensionRight) * (Math.exp(this.deflectionPoints[i].frictionCoefficient * this.deflectionAngles[i]) - 1)
        : 0; // no friction force (approximation!) if the rope is not under tension on at least one side of the deflection point
      let effectiveSlidingForce = 0; // positive sign: in direction of bodyB, negative sign: in direction of bodyA
      if (this.deflectionPointSlidingSpeeds[i] != 0) { // the rope already slides through the carabiner
        if (this.deflectionPointSlidingSpeeds[i] > 0) effectiveSlidingForce = slidingForce - frictionForce; // friction force opposes the direction of movement => different calculation depending on direction
        else effectiveSlidingForce = slidingForce + frictionForce; // note: direction of slidingForce and direction of movement usually agree, unless the rope is in a phase where it changes sliding directions
      } else { // rope doesn't move yet => the sliding force must exceed the friction force before it starts moving
        if (frictionForce < Math.abs(slidingForce)) { // if sliding force exceeds friction force
          if (slidingForce > 0) effectiveSlidingForce = slidingForce - frictionForce; // friction force opposes the sliding force => different calculation depending on direction
          else effectiveSlidingForce = slidingForce + frictionForce;
        }
      }
      
      const slidingAcc = effectiveSlidingForce / this.mass; // calculate the rope acceleration
      this.deflectionPointSlidingSpeeds[i] += slidingAcc * delta; // update sliding speed
      if ((Math.abs(this.deflectionPointSlidingSpeeds[i]) < Math.abs(slidingAcc * delta) - PHYSICS_GLOBALS.EPS) // if sliding speed close to 0 or if it changed signs
          && (frictionForce >= Math.abs(slidingForce))) // and if the friction force is bigger than the sliding force
        this.deflectionPointSlidingSpeeds[i] = 0; // then, the rope stops sliding
      const positionDelta = this.deflectionPointSlidingSpeeds[i] * delta;
      this.springStates[i].shiftRestLengthTo(this.springStates[i+1], positionDelta); // update rest lengths of adjacent segments
      // the rope ends cannot slip out of the deflection points; this can cause issues if a rope end comes really close to a deflection point
      // below, a minimal rest length is ensured for the rope segment parts nearest to the rope ends
      // if no previous segment, if the attached mass at the end is signficant (big object which cannot slip out), if the loop is at the first deflection point and if the rest length is too short
      if (this.previousSegment === null && this.bodyA.mass > 1.2 * this.mass && i == 0 && this.springStates[i].restLength < this.minRestLength / 2) {
        // undo changes
        this.springStates[i+1].shiftRestLengthTo(this.springStates[i], positionDelta);
        this.deflectionPointSlidingSpeeds[i] = 0;
      // if no following segment, if the attached mass at the end is signficant (big object which cannot slip out), if the loop is at the last deflection point and if the rest length is too short
      } else if (this.followingSegment === null && this.bodyB.mass > 1.2 * this.mass && i == this.deflectionPoints.length-1 && this.springStates[i+1].restLength < this.minRestLength / 2) {
        // undo changes
        this.springStates[i+1].shiftRestLengthTo(this.springStates[i], positionDelta);
        this.deflectionPointSlidingSpeeds[i] = 0;
      }
    }

    if (this.previousSegment !== null || !noTimeStepsForEnds)
      this.bodyA.timeStep(delta, clearForces); // execute end body (bodies) timeStep functions
    if (this.followingSegment === null && !noTimeStepsForEnds)
      this.bodyB.timeStep(delta, clearForces);
  }

  /**
   * Clear all forces currently applied to the bodies of this rope segment (does not include deflection points)
   */
  clearForces() {
    this.bodyA.clearForces();
    if (this.followingSegment === null) // consistent with timeStep behavior: bodyB only cleared if last segment in rope
      this.bodyB.clearForces();
  }

  /**
   * First time step postprocessing task: merge rope segments which are too short. Also handle the rope
   * slipping out of a deflection point.
   * @return {number} the index of this rope segment in the rope (after processing)
   */
  mergeShortParts() {
    if (this.springStates[0].restLength < this.minRestLength) { // the part between bodyA and first deflection point has become too short
      if (this.previousSegment === null) { // first rope segment
        if (this.deflectionPoints.length > 0) { // rope slips out of first deflection point
          if (this.bodyA.mass <= 1.2 * this.mass) { // rope only slips out if there is no significant mass (= big object) attached to this end
            this.springStates[0].mergeInto(this.springStates[1]);
            this.deflectionPoints.shift(); // remove deflection point from which the rope has slipped
            this.deflectionPointSlidingSpeeds.shift();
            this.springStates.shift();
          }
        } else { // no deflection points and rest length becomes smaller than minimal rest length: should not be possible
          if (PHYSICS_GLOBALS.warningsShortRopeSegments) console.warn(`first segment of rope too short: ${this.springStates[0].restLength}`);
        }
      } else { // not the first rope segment => merge with previous rope segment (delete previous rope segment as well as bodyA of this segment (= bodyB of previous segment))
        this.mass += this.previousSegment.mass; // sum masses
        if (this.previousSegment.previousSegment === null) { // if previous segment is the first segment (then this segment now becomes the first segment)
          if (this.followingSegment !== null) // and if there is a segment after this one
            this.bodyB.mass = 0.5 * this.followingSegment.mass + this.mass; // then, the new bodyA will be the belayer (which does not carry rope mass), so bodyB must carry all the weight of this segment and half of the following's one
        } else { // if previous segment is NOT the first segment
          if (this.followingSegment !== null) { // and if there is a segment after this one
            this.bodyB.mass = 0.5 * this.followingSegment.mass + 0.5 * this.mass; // bodyB carries half the weight of this and the following segment
            this.previousSegment.bodyA.mass = 0.5 * this.mass + 0.5 * this.previousSegment.previousSegment.mass; // same holds for bodyA of the previous segment (bodyA of this segment (= bodyB of previous segment) will be removed)
          } else { // if there is NO segment after this one
            this.previousSegment.bodyA.mass = this.mass + 0.5 * this.previousSegment.previousSegment.mass; // then, bodyB is the climber (which does not carry rope mass), so the new bodyA (= bodyA of previous segment) must carry all the weight of this (new) segment and half of the previous' one
          }
        }
        this.restLength += this.previousSegment.restLength; // sum rest lengths
        this.absorbSpringState(this.previousSegment, 'start');
        this.bodyA = this.previousSegment.bodyA; // the old bodyA of this segment is deleted and replaced by bodyA of the previousSegment (which will be deleted)
        this.rope.removeRopeSegment(this.indexInRope - 1); // remove the previous segment from the rope
      }
    }
    // if the part between bodyB and the last deflection point has become too short
    if (this.deflectionPoints.length > 0 && this.springStates[this.deflectionPoints.length].restLength < this.minRestLength) {
      if (this.followingSegment === null) { // last rope segment
        if (this.deflectionPoints.length > 0) { // rope slips out of last deflection point
          if (this.bodyB.mass <= 1.2 * this.mass) { // rope only slips out if there is no significant mass (= big object) attached to this end
            this.springStates[this.deflectionPoints.length].mergeInto(this.springStates[this.deflectionPoints.length - 1]);
            this.deflectionPoints.pop(); // remove deflection point from which the rope has slipped
            this.deflectionPointSlidingSpeeds.pop();
            this.springStates.pop();
          }
        } else { // no deflection points and rest length becomes smaller than minimal rest length: should not be possible
          if (PHYSICS_GLOBALS.warningsShortRopeSegments) console.warn(`last segment of rope too short: ${this.springStates[0].restLength}`);
        }
      } else { // not the last rope segment => merge with following rope segment (delete following segment as well as bodyB of this segment (= bodyA of the following segment))
        this.mass += this.followingSegment.mass; // sum masses
        if (this.followingSegment.followingSegment === null) { // if following segment is the last segment (then this segment now becomes the last segment)
          if (this.previousSegment !== null) // and if there is a segment before this one
            this.bodyA.mass = 0.5 * this.previousSegment.mass + this.mass; // then, the new bodyB will be the climber (which does not carry rope mass), so bodyA must carry all the weight of this segment and half of the previous' one
        } else { // if following segment is NOT the last segment
          if (this.previousSegment !== null) { // and if there is a segment before this one
            this.bodyA.mass = 0.5 * this.previousSegment.mass + 0.5 * this.mass; // bodyA carries half the weight of this and the previous segment
            this.followingSegment.bodyB.mass = 0.5 * this.mass + 0.5 * this.followingSegment.followingSegment.mass; // same holds for bodyB of the following segment (bodyB of this segment (= bodyA of following segment) will be removed)
          } else { // if there is NO segment before this one
            this.followingSegment.bodyB.mass = this.mass + 0.5 * this.followingSegment.followingSegment.mass; // then, bodyA is the belayer (which does not carry rope mass), so the new bodyB (= bodyB of following segment) must carry all the weight of this (new) segment and half of the following's one
          }
        }
        this.restLength += this.followingSegment.restLength; // sum rest lengths
        this.absorbSpringState(this.followingSegment, 'end');
        this.bodyB = this.followingSegment.bodyB; // the old bodyB of this segment is deleted and replaced by bodyB of the followingSegment (which will be deleted)
        this.rope.removeRopeSegment(this.indexInRope + 1); // remove the following segment from the rope
      }
    }
    return this.indexInRope;
  }

  /**
   * Second time step postprocessing task: split rope segments which are too long
   * @return {number} the index of the last fully processed rope segment in the rope (i.e. the next index might still need to be split )
   */
  splitLongParts() {
    for (let i = 0; i < this.springStates.length; i++) {
      if (this.springStates[i].restLength > this.maxRestLength) { // if segment is too long
        if (this.deflectionPoints.length == 0) throw new Error(`segment without deflection points too long: ${this.springStates[i].restLength}`);
        if (i == 0) { // part from rope segment end (closer to belayer) to first deflection point is too long
          const frac = this.defaultRestLength / this.springStates[0].restLength; // new segment with defaultRestLength will be inserted
          const newMass = this.defaultRestLength / this.restLength * this.mass; // mass of the new segment
          this.mass -= newMass; // this segment will be shortened; calculate its new mass
          // this segment will be shortened; see splitOffSpring call below
          this.restLength -= this.defaultRestLength;
          const joint = this.createSplitJoint(
            this.bodyA.pos.times(1 - frac).plus(this.deflectionPoints[0].pos.times(frac)),
            (this.previousSegment === null ? 1 : 0.5) * newMass + (this.followingSegment === null ? 1 : 0.5) * this.mass,
            this.bodyA.velocity
          );
          if (this.previousSegment !== null) this.bodyA.mass = 0.5 * newMass + 0.5 * this.previousSegment.mass; // adapt end body masses (which should change because the rope segment's mass changes)
          if (this.followingSegment !== null) this.bodyB.mass = 0.5 * this.followingSegment.mass + 0.5 * this.mass;
          const oldEndpoint = this.bodyA;
          this.bodyA = joint;
          this.insertSplitSegment(oldEndpoint, joint, newMass, this.springStates[i], 'start');
          return this.indexInRope - 1; // the current segment (this) might still be too long => process it again
        } else if (i == this.springStates.length - 1) { // part from rope segment end (closer to climber) to last deflection point is too long
          const frac = this.defaultRestLength / this.springStates[this.deflectionPoints.length].restLength; // new segment with defaultRestLength will be inserted
          const newMass = this.defaultRestLength / this.restLength * this.mass; // mass of the new segment
          this.mass -= newMass; // this segment will be shortened; calculate its new mass
          // this segment will be shortened; see splitOffSpring call below
          this.restLength -= this.defaultRestLength;
          const joint = this.createSplitJoint(
            this.bodyB.pos.times(1 - frac).plus(this.deflectionPoints[this.deflectionPoints.length - 1].pos.times(frac)),
            (this.followingSegment === null ? 1 : 0.5) * newMass + (this.previousSegment === null ? 1 : 0.5) * this.mass,
            this.bodyB.velocity
          );
          if (this.followingSegment !== null) this.bodyB.mass = 0.5 * newMass + 0.5 * this.followingSegment.mass; // adapt end body masses (which should change because the rope segment's mass changes)
          if (this.previousSegment !== null) this.bodyA.mass = 0.5 * this.previousSegment.mass + 0.5 * this.mass;
          const oldEndpoint = this.bodyB;
          this.bodyB = joint;
          this.insertSplitSegment(oldEndpoint, joint, newMass, this.springStates[i], 'end');
          return this.indexInRope - 1; // the current segment (this) might still be too long => process it again
        } else {
          throw new Error(`Currently not supported: rope segment splitting between deflection points! Length: ${this.springStates[i].restLength}`);
        }
      }
    }
    return this.indexInRope;
  }

  /**
   * Join the springs at the shared boundary, then move the neighbor's remaining
   * springs and deflections in rope order.
   * @param {RopeSegment} neighbor
   * @param {'start'|'end'} side the side of this segment that the neighbor occupies
   */
  absorbSpringState(neighbor, side) {
    const prepend = side === 'start';
    const boundarySpring = prepend ? neighbor.springStates.pop() : neighbor.springStates.shift();
    boundarySpring.mergeInto(this.springStates[prepend ? 0 : this.deflectionPoints.length]);
    const state = [
      [this.springStates, neighbor.springStates],
      [this.deflectionPointSlidingSpeeds, neighbor.deflectionPointSlidingSpeeds],
      [this.deflectionPoints, neighbor.deflectionPoints]
    ];
    for (const [destination, source] of state) {
      if (prepend) {
        while (source.length > 0)
          destination.unshift(source.pop());
      } else {
        while (source.length > 0)
          destination.push(source.shift());
      }
    }
  }

  /**
   * Register a new joint before replacing the endpoint of the shortened segment.
   * @param {V} position joint position in meters
   * @param {number} mass joint mass in kilograms
   * @param {V} velocity the old endpoint velocity in meters per second
   * @return {Body}
   */
  createSplitJoint(position, mass, velocity) {
    const joint = new Body(...position.arr, mass, 'rope joint');
    if (this.parentWorld)
      this.parentWorld.addBody(joint);
    else
      console.warn(`New body created while splitting a rope segment, but parent physics world is unknown. Segment id: ${this.id}.`);
    joint.velocity = velocity;
    return joint;
  }

  /**
   * Insert a new segment and transfer its share of the existing spring state.
   * @param {Body} oldEndpoint the original endpoint at the side being split
   * @param {Body} joint the new joint shared with the shortened segment
   * @param {number} mass new segment mass in kilograms
   * @param {Spring} spring the spring spanning the new joint
   * @param {'start'|'end'} side the side to split off from the existing spring
   */
  insertSplitSegment(oldEndpoint, joint, mass, spring, side) {
    const atStart = side === 'start';
    const endA = atStart ? oldEndpoint : joint;
    const endB = atStart ? joint : oldEndpoint;
    const segment = new RopeSegment(endA, endB, mass,
      this.defaultRestLength, this.minRestLength, this.maxRestLength,
      this.defaultRestLength, this.elasticityConstant, this.ropeModel,
      this.dampingCoefficient, this.internalDamping
    );
    segment.springStates = [spring.splitOffSpring(this.defaultRestLength, joint, side)];
    segment.parentWorld = this.parentWorld;
    this.rope.insertRopeSegment(atStart ? this.indexInRope : this.indexInRope + 1, segment);
  }
}

/**
 * A static sling which cannot extend (much) beyond its rest length
 */
class StaticSling extends Rope {
  /**
   * Create a new static sling
   * @param {number} [length=0.2] the length of the sling in meters
   * @param {number} [segments=3] the number of sling segments to use for modelling the sling (see Rope)
   * @param {Body} [end1] the body attached to one end of the sling (default is a body in the origin which is fixed, i.e., which cannot move)
   * @param {Body} [end2] the body attached to the other end (default is a point mass of 40 g, hanging straight below the other, fixed sling end (in y-direction))
   * @param {number} [maxExtension=0.005] the maximal extension tolerated for this sling beyond the assigned length in meters
   */
  constructor(length = 0.2, segments = 3, end1 = new Body(0, 0, 0, 0, 'bolt'), end2 = new Body(0, -length, 0, 0.04, 'carabiner'), maxExtension = 0.005) {
    super(length, segments, end1, end2);
    /** @type {string} a name for the body */
    this.name = 'sling';
    /** @type {number} the maximal extension tolerated for this sling beyond the assigned length in meters */
    this.maxExtension = maxExtension;
  }

  /**
   * Execute a time step for all bodies in the sling. In addition to what the Rope's timeStep method does, this method
   * ensures that the sling does not extend beyond the given maximal extension.
   * @param {number} delta the length of the time step in seconds
   * @param {boolean} [clearForces=true] whether to clear all forces currently applied to the bodies
   * @param {boolean} [noTimeStepsForEnds=false] whether to exclude the rope end bodies from time stepping (useful if they are time-stepped separately)
   */
  timeStep(delta, clearForces = true, noTimeStepsForEnds = false) {
    // Keep the force actually used during this interval. Body.timeStep
    // clears it, and the next force evaluation belongs to the next step.
    const bolt = this.bodies[0];
    const force = bolt.appliedForces;
    super.timeStep(delta, clearForces, noTimeStepsForEnds);
    const impulse = StaticSling.limitExtension(bolt, this.bodies.at(-1), this.restLength + this.maxExtension);
    if (bolt.mass === 0)
      this.parentWorld?.stepObserver?.boltStep?.(bolt.id, delta, force, impulse);
  }

  /**
   * Apply the historical position and velocity projections. The latter
   * removes separating speed with impulse J = vRad / (1/mA + 1/mB).
   * A fixed support receives this impulse even though its velocity stays
   * zero. The position projection itself supplies no momentum change.
   * @return {V|undefined} impulse on end A in N s, or undefined if zero
   */
  static limitExtension(bodyA, bodyB, limit) {
    const diff = bodyB.pos.minus(bodyA.pos); // vector pointing from end 1 to end 2 of sling
    const len = diff.norm(); // distance of the two sling ends
    if (len < PHYSICS_GLOBALS.EPS) return;

    const dir = diff.times(1 / len); // vector of length 1 pointing from end 1 to end 2 of sling
    const excess = len - limit; // excess sling length

    // sling slack or just below limit => do nothing
    if (excess <= 0) return;

    // Distribute corrections in proportion to inverse mass.
    const invMassA = bodyA.mass > 0 && !bodyA.held ? 1 / bodyA.mass : 0;
    const invMassB = bodyB.mass > 0 && !bodyB.held ? 1 / bodyB.mass : 0;
    const invMassSum = invMassA + invMassB;
    if (invMassSum === 0) return; // both sling end points are fixed => do nothing

    // position projection
    const corr = dir.times(excess);
    if (invMassA > 0)
      bodyA.pos = bodyA.pos.plus(corr.times( invMassA / invMassSum));
    if (invMassB > 0)
      bodyB.pos = bodyB.pos.plus(corr.times(-invMassB / invMassSum));

    // remove separating radial velocity
    const relativeVelocity = bodyB.velocity.minus(bodyA.velocity);
    const vRad = relativeVelocity.dot(dir);
    if (vRad > 0) {
      const velocityCorr = dir.times(vRad);
      if (invMassA > 0)
        bodyA.velocity = bodyA.velocity.plus(velocityCorr.times( invMassA / invMassSum));
      if (invMassB > 0)
        bodyB.velocity = bodyB.velocity.plus(velocityCorr.times(-invMassB / invMassSum));
      return velocityCorr.times(1 / invMassSum);
    }
  }
}

/**
 * A massless tether constrains an existing harness after the climbing rope
 * has advanced it. It contributes no gravity, springs or endpoint updates
 * of its own. This is a single projection per step, so simultaneous wall
 * and sling impacts are less accurate than the coupled Rust solution.
 */
class HarnessTether {
  constructor(bolt, harness, length) {
    if (harness.mass <= 0 || !Number.isFinite(length) || length <= 0 ||
        harness.pos.minus(bolt.pos).norm() > length + 1e-13)
      throw Error('A belayer tether needs a moving belayer within reach of its bolt.');
    this.id = PHYSICS_GLOBALS.idCounter++;
    this.bolt = bolt;
    this.harness = harness;
    this.length = length;
  }

  project(delta, observer) {
    const impulse = StaticSling.limitExtension(this.bolt, this.harness, this.length);
    observer?.boltStep?.(this.bolt.id, delta, this.bolt.appliedForces, impulse);
  }

  /**
   * Reconstruct the massless tether at a sample, without feeding any force
   * back to the harness. Use the same initial shape as Rust SlingShape::place.
   * In a convex half-space a straight link is clear if both vertices are clear.
   * @param {{normal:V,shift:number}[]} barriers outward unit normals and offsets in metres
   * @return {RopeSample} ordered points, including the two actual attachments
   */
  sample(barriers = []) {
    const a = this.bolt.pos, b = this.harness.pos;
    const points = HarnessTether.fold(a, b, this.length, barriers);
    return {type:'rope', name:'sling', id:this.id, segmentPositions:points.map(p => p.arr), elongation:0};
  }

  /** For N links turning through 2u at each joint the chord is
   * L sin(Nu)/(N sin u). Bisect for u, then rotate the arc about the chord
   * until the whole sling clears both the wall and the floor. All distances
   * are in metres. Only the displayed geometry uses this construction.
   */
  static fold(a, b, length, barriers) {
    const n = 12;
    const span = b.minus(a);
    const distance = span.norm();
    const line = Array.from({length:n+1}, (_,i) => a.plus(span.times(i/n)));
    line[n] = b;
    if (distance >= length * (1 - 32 * Number.EPSILON)) return line;

    let lo = 0, hi = Math.PI / n;
    for (let j = 0; j < 48; j++) {
      const u = (lo + hi) / 2;
      if (Math.sin(n*u) / (n*Math.sin(u)) > distance / length) lo = u;
      else hi = u;
    }
    const turn = (lo + hi) / 2;
    const axis = distance ? span.normalize() : new V(1,0,0);
    const down = new V(0,-1,0);
    let side = down.minus(axis.times(down.dot(axis)));
    if (side.norm() < 1e-8) side = new V(1,0,0).minus(axis.times(axis.x));
    side = side.normalize();
    const across = axis.cross(side);
    const tolerance = 32 * Number.EPSILON * Math.max(1, length, a.norm(), b.norm());
    const clear = p => barriers.every(({normal,shift}) => normal.dot(p) >= shift - tolerance);
    for (let k = 0; k < 16; k++) {
      // Prefer gravity, then try alternate sides at 22.5 degree intervals.
      const angle = Math.ceil(k/2) * Math.PI / 8 * (k%2 ? 1 : -1);
      const bend = side.times(Math.abs(angle) === Math.PI/2 ? 0 : Math.cos(angle)).plus(across.times(Math.sin(angle)));
      for (let i = 1; i < n; i++) {
        const theta = (n + 1 - 2*i) * turn;
        const tangent = axis.times(Math.cos(theta)).plus(bend.times(Math.sin(theta)));
        line[i] = line[i-1].plus(tangent.times(length/n));
        if (!clear(line[i])) break;
        if (i === n-1) return line;
      }
    }

    // A very long arc can curl behind the bolt in every orientation.
    // Two straight half-length legs meet on the perpendicular bisector.
    // Bend parallel to one plane and choose the sign facing out of the other.
    const height = 0.5 * Math.sqrt((length-distance) * (length+distance));
    for (const transverse of [across, side, ...barriers.map(p => axis.cross(p.normal))]) {
      if (transverse.norm() < 1e-8) continue;
      for (const sign of [1,-1]) {
        const offset = transverse.normalize().times(sign * height);
        if (!clear(a.plus(span.times(0.5)).plus(offset))) continue;
        for (let i = 1; i < n; i++)
          line[i] = a.plus(span.times(i/n)).plus(offset.times(2*Math.min(i,n-i)/n));
        return line;
      }
    }
    throw Error('Cannot place this tether between the supplied barriers.');
  }
}

/**
 * A physical body (a point mass in the current implementation)
 */
class Body {
  /**
   * Create a new body (a new point mass)
   * @param {number} [x=0] x coordinate of the new point mass (in meters)
   * @param {number} [y=0] y coordinate of the new point mass (in meters)
   * @param {number} [z=0] z coordinate of the new point mass (in meters)
   * @param {number} [mass=0] mass (in kilograms) of the new point mass (default is 0, which means that the body is fixed and cannot move)
   * @param {string} [name] a name for the created body
   */
  constructor(x = 0, y = 0, z = 0, mass = 0, name = 'body') {
    // mass 0: body cannot move
    /** @type {number} unique body id */
    this.id = PHYSICS_GLOBALS.idCounter;
    PHYSICS_GLOBALS.idCounter++;
    /** @type {string} a name for the body */
    this.name = name;
    /** @type {V} current position of the body (in 3D and in meters) */
    this.pos = new V(x, y, z);
    /** @type {V} current velocity of the body (in m/s) */
    this.velocity = new V(0, 0, 0);
    /** @type {V} current forces applied to the body (in Newton); forces are applied in every time step of the simulation */
    this.appliedForces = new V(0, 0, 0);
    /** @type {number} mass of the body (in kilograms) */
    this.mass = mass;
    /** @type {number} damping coefficient for the velocity (1 = no damping, 0 = body doesn't move, all velocity absorbed immediately) */
    this.velocityDamping = 1; // 0.9;
    /** A temporary hold fixes the position without changing the mass
     * used for gravity, rope damping or the next unconstrained step. */
    this.held = false;
    /** @type {number} friction coefficient of the body (the higher, the more friction occurs between a carabiner and the rope) */
    this.frictionCoefficient = 0.125;
    /** @type {PhysicsWorld} the parent world of this body */
    this.parentWorld = null;
  }

  /**
   * Clear all forces currently applied to the body
   */
  clearForces() {
    this.appliedForces = new V(0, 0, 0);
  }

  /**
   * Apply a force to the body
   * @param {V} f the force (in Newton) which should be applied
   */
  applyForce(f) {
    this.appliedForces = this.appliedForces.plus(f);
  }

  /**
   * Apply gravity to the body
   * @param {V} f the gravity acceleration vector in m / s^2
   */
  applyGravity(f) {
    this.appliedForces = this.appliedForces.plus(f.times(this.mass));
    /** @type {V} the gravity acceleration vector in m / s^2 used during the last applyGravity call */
    this.lastGravityVector = f;
  }

  /**
   * Execute a time step for this body. Accelerates the body according to the forces which are currently applied, and moves the body
   * according to its current speed.
   * @param {number} delta the length of the time step in seconds
   * @param {boolean} [clearForces=true] whether to clear all forces currently applied to the body
   * @param {boolean} [applyChanges=true] whether to update the body position (default is true). Velocity is always updated
   * @return {void|V} returns nothing if applyChanges is true, otherwise, the function returns the vector containing the body's displacement within the current time step in meters
   */
  timeStep(delta, clearForces = true, applyChanges = true) {
    if (this.mass > 0 && !this.held) { // if the body can move
      const acceleration = this.appliedForces.times(1 / this.mass); // calculate acceleration
      this.velocity = this.velocity.plus(acceleration.times(delta)).times(Math.pow(this.velocityDamping, delta)); // update velocity, including potential damping
      if (applyChanges)
        this.pos = this.pos.plus(this.velocity.times(delta)); // update body position
    }
    // Observe this step before clearing its force or applying the world's barriers.
    this.parentWorld?.stepObserver?.bodyStep?.(this.id, delta, this.appliedForces.norm(), this.velocity.norm());
    if (clearForces) this.clearForces();
    if (!applyChanges)
      return this.velocity.times(delta); // return displacement if the displacement was not actually applied
  }
  
  /**
   * The current kinetic energy of the body (in Joule)
   * @type {number}
   */
  get currentKineticEnergy() {
    return 0.5 * this.velocity.normsq() * this.mass;
  }

  /**
   * The current potential energy of the body (in Joule); depends on the vector supplied to the applyGravity function
   * @type {number}
   */
  get currentPotentialEnergy() {
    if (typeof this.lastGravityVector === 'undefined')
      return 0;
    return - this.pos.dot(this.lastGravityVector) * this.mass;
  }

  /**
   * Sample the current point mass, including the current force accumulator.
   * @return {BodySample}
   */
  sample() {
    return {
      type: 'point mass',
      id: this.id,
      name: this.name,
      position: this.pos.arr,
      forces: {current: this.appliedForces.norm()},
      energy: {
        kinetic: this.currentKineticEnergy,
        potential: this.currentPotentialEnergy
      },
      speed: {current: this.velocity.norm()}
    };
  }
}
