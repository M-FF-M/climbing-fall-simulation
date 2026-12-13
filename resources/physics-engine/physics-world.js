
/** @type {number} gravity acceleration constant in m/s^2 */
const GRAVITY_OF_EARTH = 9.807;
/** @type {V} gravity acceleration vector pointing downward along the y-axis (i.e. y-axis is height above ground) */
const GRAVITY_VEC = new V(0, -GRAVITY_OF_EARTH, 0);

/**
 * @typedef {Object} WorldBodyEntry
 * @property {Body|Rope} body
 * @property {boolean} timeStepping whether the world directly advances this body
 * @property {boolean} capturing whether this body is included in samples
 */

/**
 * The physics world contains all objects which are relevant to the physics simulation
 */
class PhysicsWorld {
  /**
   * Create a new physics world
   */
  constructor() {
    /** @type {WorldBodyEntry[]} body registrations in insertion order */
    this.bodyEntries = [];
    /** @type {Map<number, WorldBodyEntry>} lookup of the same records by body ID */
    this.bodyEntriesById = new Map();
    /** @type {{normal:V, shift:number, name:string}[]} an array containing all barriers of the physics world */
    this.barriers = [];
    /** @type {PhysicsStepObserver|null} optional observer for diagnostics at the points where values are computed */
    this.stepObserver = null;
    /** @type {HarnessTether[]} Links between existing bodies, with no mass to integrate. */
    this.tethers = [];
  }
  
  /**
   * Add a body to the physics world. When adding a rope, all its constituent bodies will also be added automatically.
   * When adding a rope with capturing=true, the bodies at its ends will also be added with capturing=true, but all constituent
   * bodies of a rope will always be added with timeStepping=false as the rope's timeStep and applyGravity functions already
   * propagate to the constituent bodies. If the body to add is already present, overwrite the timeStepping and capturing
   * parameters associated to it.
   * @param {Body|Rope} body the body to add
   * @param {boolean} [timeStepping=false] whether time stepping should be executed for this body when calling the timeStep function
   * @param {boolean} [capturing=false] whether this body's state should be captured when calling the sample function
   */
  addBody(body, timeStepping = false, capturing = false) {
    const existing = this.bodyEntriesById.get(body.id);
    if (existing) {
      existing.timeStepping = timeStepping;
      existing.capturing = capturing;
      return;
    }
    const entry = {body, timeStepping, capturing};
    body.parentWorld = this;
    this.bodyEntries.push(entry);
    this.bodyEntriesById.set(body.id, entry);
    if (body instanceof Rope) {
      for (let i = 0; i < body.bodies.length; i++) {
        if (!capturing || (i > 0 && i < body.bodies.length - 1))
          this.addBody(body.bodies[i]);
        else
          this.addBody(body.bodies[i], false, true);
      }
      for (const ropeSeg of body.ropeSegments)
        ropeSeg.parentWorld = this;
    }
  }

  /**
   * Add a body to the physics world, if it isn't already contained in the world. Calls addBody if the body is not
   * already contained in the world. This method does not overwrite the timeStepping and capturing parameters associated
   * to a body which is already contained in the physics world.
   * @param {Body|Rope} body the body to add
   * @param {boolean} [timeStepping=false] whether time stepping should be executed for this body when calling the timeStep function
   * @param {boolean} [capturing=false] whether this body's state should be captured when calling the sample function
   */
  addBodyIfNotPresent(body, timeStepping = false, capturing = false) {
    if (this.bodyEntriesById.has(body.id))
      return;
    this.addBody(body, timeStepping, capturing);
  }

  /**
   * Remove a body from the physics world
   * @param {Body|Rope} body the body to remove
   */
  removeBody(body) {
    const entry = this.bodyEntriesById.get(body.id);
    if (!entry)
      return;
    this.bodyEntries.splice(this.bodyEntries.indexOf(entry), 1);
    this.bodyEntriesById.delete(body.id);
    body.parentWorld = null;
    if (body instanceof Rope) {
      for (const subBody of body.bodies)
        this.removeBody(subBody);
      for (const ropeSeg of body.ropeSegments)
        ropeSeg.parentWorld = null;
    }
  }

  /**
   * Add a barrier to the physics world which no objects may pass (blocks an entire half-space for all objects)
   * @param {V} normalVec the normal vector of the barrier, which must have length 1 and should point away from the half-space which is blocked
   * @param {V} pointInBarrier a point lying on the barrier
   * @param {string} name a name for the barrier
   */
  addBarrier(normalVec, pointInBarrier, name) {
    if (Math.abs(normalVec.normsq() - 1) > PHYSICS_GLOBALS.EPS)
      throw new Error('A normal vector of a barrier must have length 1!');
    const barrierInfo = {
      normal: normalVec,
      shift: normalVec.dot(pointInBarrier),
      name: name
    };
    this.barriers.push(barrierInfo);
  }
  
  /**
   * Ensure that all objects satisfy the constraints imposed by barriers (blocked half-spaces). In particular, if a body is located
   * within a blocked half-space, it will be moved to the closest unblocked point directly on the barrier. Any velocity components
   * pointing into the blocked half-space will be nullified.
   */
  ensureBarrierConstraints() {
    for (const {body} of this.bodyEntries) {
      if (body instanceof Rope || body.held) continue;
      for (const barrier of this.barriers) {
        const dist = barrier.normal.dot(body.pos);
        if (dist <= barrier.shift) {
          body.pos = body.pos.plus(barrier.normal.times(barrier.shift - dist));
          const velocityIntoBarrier = -barrier.normal.dot(body.velocity);
          if (velocityIntoBarrier > 0)
            body.velocity = body.velocity.plus(barrier.normal.times(velocityIntoBarrier));
          // Projecting onto the floor can put a joint back through an
          // overhang. Finish along the floor, keeping both gaps nonnegative.
          if (this.barriers.length === 2 && barrier === this.barriers[1])
            this.resolveCorner(body, this.barriers[0], barrier);
        }
      }
    }
  }

  /** Resolve the remaining contact along the second plane. The component
   * t of the first unit normal parallel to that plane satisfies n·t = |t|².
   * A displacement of -gap t/|t|² therefore closes just the first gap.
   */
  resolveCorner(body, first, second) {
    const n = first.normal;
    const gap = n.dot(body.pos) - first.shift;
    if (gap > 0 || n.dot(second.normal) >= 0) return;
    const tangent = n.minus(second.normal.times(n.dot(second.normal)));
    const scale = tangent.normsq();
    if (scale < 1e-14) return;
    if (gap < 0) body.pos = body.pos.minus(tangent.times(gap / scale));
    const inward = n.dot(body.velocity);
    if (inward < 0) body.velocity = body.velocity.minus(tangent.times(inward / scale));
  }

  /**
   * Execute a time step for this physics world. Calls the timeStep and applyGravity (and potentially applyRopeForces) methods
   * of all bodies in the world which were added with parameter timeStepping=true (see addBody). Also calls ensureBarrierConstraints.
   * Note that this method first executes a time step with the forces currently applied to the bodies, then ensures barrier
   * constraints, and then applies appropriate gravity and rope forces for the new body positions. This is intended behavior,
   * but this also means that forces have to be initialized before the first real time step. Call the method with delta=0 to
   * initialize forces.
   * @param {number} delta the length of the time step in seconds (set to 0 to only initialize forces)
   */
  timeStep(delta) {
    // Rope updates may insert or remove joints during this traversal.
    // Walk the live array by position to preserve the original update order.
    for (const {body, timeStepping} of this.bodyEntries) {
      if (!timeStepping) continue;
      if (delta > 0)
        body.timeStep(delta);
      else
        body.clearForces();
    }
    this.ensureBarrierConstraints();
    // Project the harness only after its ordinary integration. Both ends
    // are in the permitted half-spaces, as is every point between them.
    if (delta > 0) {
      for (const tether of this.tethers) tether.project(delta, this.stepObserver);
    }
    for (const {body, timeStepping} of this.bodyEntries) {
      if (!timeStepping) continue;
      body.applyGravity(GRAVITY_VEC);
      if (body instanceof Rope)
        body.applyRopeForces();
    }
  }

  /**
   * Capture a snapshot of the current state of the bodies in this world. Only bodies added with parameter
   * capturing=true (see addBody) will be taken into account.
   * @return {(BodySample|RopeSample)[]} an array with the captured snapshots for every relevant body
   */
  sample() {
    const samples = this.capturedBodies.map(body => body.sample());
    for (const tether of this.tethers) samples.push(tether.sample(this.barriers));
    return samples;
  }

  /**
   * An array of all bodies which were added with parameter capturing=true (see addBody) 
   * @type {(Body|Rope)[]}
   */
  get capturedBodies() {
    const bodies = [];
    for (const {body, capturing} of this.bodyEntries) {
      if (capturing)
        bodies.push(body);
    }
    return bodies;
  }

  /**
   * Remove all bodies and barriers from the physics world
   */
  clear() {
    for (const {body} of this.bodyEntries) {
      body.parentWorld = null;
      if (body instanceof Rope) {
        for (const subBody of body.bodies)
          subBody.parentWorld = null;
        for (const ropeSeg of body.ropeSegments)
          ropeSeg.parentWorld = null;
      }
    }
    this.bodyEntries.length = 0;
    this.tethers.length = 0;
    this.bodyEntriesById.clear();
    this.barriers = [];
  }
}

/**
 * Optional callbacks for measuring a run. They receive scalar values and cannot
 * change the state being integrated. The callbacks are also used for updates
 * delegated through a rope, including the bodies at its endpoints.
 * @typedef {Object} PhysicsStepObserver
 * @property {(id: number, delta: number, force: V, impulse?: V) => void} [boltStep]
 *           Fixed sling support, step duration in seconds, applied force
 *           in N and optional velocity correction impulse in N s.
 * @property {(id: number, delta: number, force: number, speed: number) => void} [bodyStep]
 *           Current net force in newtons before clearing, speed in m/s after integration,
 *           and the duration in seconds of this body update.
 * @property {(id: number, speed: number) => void} [ropeStep] Climber-side speed after rope postprocessing.
 * @property {(id: number, force: number, climber: number, belayer: number, elongation: number) => void} [ropeForces]
 *           Whole-rope and end-segment tensions in newtons after applying forces,
 *           and elongation as a fraction of the original rope length.
 */

/**
 * @typedef {Object} ClimbingFallInput
 * @property {number} wallAngle wall overhang in degrees
 * @property {number} belayerWallDistance horizontal wall distance in meters
 * @property {number[]} climberPosition resolved initial coordinates in meters
 * @property {number[]} belayerPosition resolved initial coordinates in meters
 * @property {number} climberMass mass in kilograms
 * @property {number} belayerMass mass in kilograms (zero for a fixed anchor)
 * @property {{boltPosition: number[], length: number}} [belayerSling] wall bolt and tether length in metres
 * @property {number[][]} boltPositions resolved bolt coordinates in rope order, in meters
 * @property {boolean} drawSlings whether each quickdraw is connected to its bolt by a static sling
 * @property {number[]} [slingLengths] lengths in metres, indexed in rope order from the belayer
 * @property {number} [frictionCoefficient] dimensionless friction coefficient at quickdraws
 * @property {number} slack extra rope length in meters
 * @property {number} [settleSeconds] pre-release hold in seconds, zero for historical releases
 * @property {number} ropeSegments initial number of rope segments
 * @property {Object} ropeSettings material and damping settings in the units accepted by Rope
 * @property {number|null} groundLevel floor height in meters, or null for no floor
 */

/** Assembles one climbing fall from resolved physical inputs. */
class ClimbingFallWorld {
  /**
   * @param {ClimbingFallInput} input
   */
  constructor(input) {
    this.physicsWorld = new PhysicsWorld();
    const world = this.physicsWorld;
    const wallRadians = Math.PI * input.wallAngle / 180;

    this.climber = new Body(...input.climberPosition, input.climberMass, 'climber');
    world.addBody(this.climber, false, true);
    this.anchor = new Body(...input.belayerPosition, input.belayerMass, 'belayer');
    world.addBody(this.anchor, false, true);

    let ropeLength = 0;
    const deflectionPoints = [];
    let lastPosition = this.anchor.pos;
    for (const [index, position] of input.boltPositions.entries()) {
      const slingLength = input.slingLengths?.[index] ?? 0.2;
      const bolt = new Body(...position, 0, 'bolt');
      let carabinerPosition = bolt.pos;
      if (input.drawSlings) {
        if (!(slingLength > 0) || !Number.isFinite(slingLength)) throw Error('Invalid sling length.');
        // A plumb sling clears an overhang. On a slab the eye rests on
        // the wall, one sling length down its steepest descent.
        const slingAngle = Math.PI * (90 + input.wallAngle) / 180;
        const offset = input.wallAngle < 0
          ? new V(Math.cos(slingAngle) * slingLength, -Math.sin(slingAngle) * slingLength, 0)
          : new V(0, -slingLength, 0);
        carabinerPosition = bolt.pos.plus(offset);
        // A low bolt cannot support a fully hanging draw. Lay the eye
        // outwards on the floor at the same lateral coordinate, before
        // measuring the rope path or distributing the sling joints.
        if (input.groundLevel !== null && carabinerPosition.y < input.groundLevel) {
          const drop = bolt.pos.y - input.groundLevel;
          if (drop < 0) throw Error('A quickdraw bolt must be at or above the floor.');
          const reach = Math.sqrt(Math.max(0, (slingLength - drop) * (slingLength + drop)));
          carabinerPosition = new V(bolt.pos.x + reach, input.groundLevel, bolt.pos.z);
        }
      }

      const draw = new Body(...carabinerPosition.arr, input.drawSlings ? 0.04 : 0, 'quickdraw');
      if (input.frictionCoefficient !== undefined)
        draw.frictionCoefficient = input.frictionCoefficient;
      // If there is a sling, its timestep already updates both endpoints.
      world.addBody(draw, !input.drawSlings, true);
      deflectionPoints.push(draw);
      ropeLength += draw.pos.minus(lastPosition).norm();
      lastPosition = draw.pos;

      if (input.drawSlings) {
        world.addBody(bolt, false, true);
        world.addBody(new StaticSling(slingLength, 3, bolt, draw), true, true);
      }
    }

    ropeLength += this.climber.pos.minus(lastPosition).norm() + input.slack;
    this.deflectionPoint = deflectionPoints[deflectionPoints.length - 1] ?? null;
    this.route = [this.anchor, ...deflectionPoints, this.climber];
    this.rope = new Rope(ropeLength, input.ropeSegments, this.anchor, this.climber, input.ropeSettings, ...deflectionPoints);
    world.addBody(this.rope, true, true);

    if (input.belayerSling) {
      const {boltPosition, length} = input.belayerSling;
      const bolt = new Body(...boltPosition, 0, 'bolt');
      world.addBody(bolt, false, true);
      this.belayerTether = new HarnessTether(bolt, this.anchor, length);
      world.tethers.push(this.belayerTether);
    }

    world.addBarrier(new V(Math.cos(wallRadians), -Math.sin(wallRadians), 0), new V(-input.belayerWallDistance, 0, 0), 'wall');
    if (input.groundLevel !== null)
      world.addBarrier(new V(0, 1, 0), new V(0, input.groundLevel, 0), 'floor');

    const fallHeight = input.climberPosition[1] - (this.deflectionPoint?.pos.y ?? 0);
    /** Physical setup measurements used by the UI and headless callers. */
    this.summary = {
      fallFactor: fallHeight > 0 ? 2 * fallHeight / ropeLength : 0,
      gravityOnClimber: GRAVITY_OF_EARTH * input.climberMass,
      gravityOnBelayer: GRAVITY_OF_EARTH * input.belayerMass,
      ropeMass: this.rope.mass,
      ropeSegments: input.ropeSegments,
      segmentLength: this.rope.defaultSegmentLength,
      minSegmentLength: this.rope.minSegmentLength
    };
  }

  /** Hold both ends and every guide simultaneously. The points in the
   * rope between them remain free, as do the material sliding coordinates.
   * Settle only from a valid preview, with all contacts already projected.
   */
  holdRoute() {
    this.physicsWorld.ensureBarrierConstraints();
    this.releaseVelocities = this.route.map(body => body.velocity);
    for (const body of this.route) {
      body.held = true;
      body.velocity = new V(0, 0, 0);
    }
  }

  /** Restore only the prescribed route velocities. Rope-joint velocities,
   * spring memory, mesh and friction state carry through into the fall.
   */
  releaseRoute() {
    for (const [i, body] of this.route.entries()) {
      body.held = false;
      body.velocity = this.releaseVelocities[i];
    }
    this.releaseVelocities = null;
  }
}
