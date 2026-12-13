
/**
 * Page layout for displaying the progress and result of the fall simulation
 */
class FallSimulationLayout {
  /**
   * Create a new page layout for the fall simulation and the setup of the simulation.
   * Attention: this object should only be created once, and it does expect the setup UI to be present directly within the HTML body already, under the id #setup-mask,
   * as well as the menu UI to be present under the id #simulation-menu.
   */
  constructor() {
    /** @type {HTMLDivElement} overall layout container */
    this.flexContainer = document.createElement('div');
    this.flexContainer.setAttribute('id', 'flex-container');
    /** @type {number} 0 = default setting, 1 = show less elements (because of a small display), 2 = show even less elements */
    this.saveSpace = 0;
    this.updateViewportMode();
    /** @type {HTMLDivElement} left (or top) panel */
    this.leftPanel = document.createElement('div');
    this.leftPanel.classList.add('panel');
    this.leftPanel.classList.add('panel-left');
    this.flexContainer.appendChild(this.leftPanel);
    /** @type {HTMLDivElement} draggable resize element */
    this.draggableResizer = document.createElement('div');
    this.draggableResizer.classList.add('resizer');
    const resizerBullets = document.createElement('div');
    resizerBullets.classList.add('resizer-bullets');
    resizerBullets.textContent = '••••';
    this.draggableResizer.appendChild(resizerBullets);
    this.flexContainer.appendChild(this.draggableResizer);
    /** @type {HTMLDivElement} right (or bottom) panel */
    this.rightPanel = document.createElement('div');
    this.rightPanel.classList.add('panel');
    this.rightPanel.classList.add('panel-right');
    this.flexContainer.appendChild(this.rightPanel);

    /** @type {HTMLDivElement} head panel with general information / headline */
    this.headPanel = document.createElement('div');
    this.headPanel.classList.add('left-head');
    this.headPanel.textContent = 'Climbing fall simulation';
    this.leftPanel.appendChild(this.headPanel);
    /** @type {HTMLDivElement[]} main body panels (display the simulation result) */
    this.bodyPanels = [];

    /** @type {HTMLDivElement[]} the subpanels of the right (or bottom) panel */
    this.rightSubpanels = [];
    this.rightSubpanels.push(document.createElement('div'));
    this.rightSubpanels[0].classList.add('section');
    this.rightSubpanels[0].textContent = 'Please wait…';
    this.rightPanel.appendChild(this.rightSubpanels[0]);
    this.adjustPanelNumber(1, 1);

    document.body.appendChild(this.flexContainer);

    /** @type {HTMLDivElement} the div element containing the UI for the simulation parameter selection */
    this.setupMask = document.getElementById('setup-mask');
    if (this.setupMask === null)
      throw new Error('FallSimulationLayout expects a node with id setup-mask to be present directly in the HTML body!');
    document.body.removeChild(this.setupMask);

    /** @type {HTMLDivElement} the div element containing the UI for the simulation menu (which can be accessed when viewing simulation results) */
    this.simulationMenu = document.getElementById('simulation-menu');
    if (this.simulationMenu === null)
      throw new Error('FallSimulationLayout expects a node with id simulation-menu to be present directly in the HTML body!');
    this.simulationMenu.style.display = 'none';

    /** @type {boolean} whether the resizer is currently dragged by the user */
    this.resizerIsDragged = false;
    /** @type {number} the id of the currently active pointer */
    this.activePointerId = null;
    const startDrag = (evt) => {
      if (evt.pointerType === 'mouse' && evt.button !== 0) return;
      evt.preventDefault();
      this.resizerIsDragged = true;
      this.activePointerId = evt.pointerId;
      this.draggableResizer.setPointerCapture(this.activePointerId);
      document.body.style.userSelect = 'none';
    };
    const processDrag = (evt) => {
      if (!this.resizerIsDragged || evt.pointerId !== this.activePointerId) return;
      if (this.flexContainer.classList.contains('split-vertical')) {
        const percent = Math.max(2, Math.min(98, (evt.clientX / window.innerWidth) * 100));
        this.leftPanel.style.flexBasis = percent + '%';
        this.rightPanel.style.flexBasis = (100 - percent) + '%';
      } else {
        const percent = Math.max(2, Math.min(98, (evt.clientY / window.innerHeight) * 100));
        this.leftPanel.style.flexBasis = percent + '%';
        this.rightPanel.style.flexBasis = (100 - percent) + '%';
      }
    };
    const stopDrag = (evt) => {
      const correctPointer = (typeof evt !== 'object') || (typeof evt.pointerId !== 'number') || (evt.pointerId === this.activePointerId);
      if (this.resizerIsDragged && correctPointer) {
        try { this.draggableResizer.releasePointerCapture(this.activePointerId); } catch (e) {  }
        this.resizerIsDragged = false;
        this.activePointerId = null;
        document.body.style.userSelect = 'auto';
      }
    };
    this.draggableResizer.addEventListener('pointerdown', evt => startDrag(evt));
    this.draggableResizer.addEventListener('pointermove', evt => processDrag(evt));
    this.draggableResizer.addEventListener('pointerup', evt => stopDrag(evt));
    this.draggableResizer.addEventListener('pointercancel', evt => stopDrag(evt));
    this.draggableResizer.addEventListener('lostpointercapture', evt => stopDrag(evt));
    window.addEventListener('blur', evt => stopDrag(evt));
    window.addEventListener('resize', () => {
      this.updateViewportMode();
      this.updatePanelsAfterResize();
    });

    /** @type {number} index of the last drawn frame in the snapshots array */
    this.lastFrameDrawn = 0;
    /** @type {number} time at which the last frame was drawn in seconds (since 1970) */
    this.lastFrameGlobTime = 0;
    /** @type {number} simulation time of the last frame which was drawn */
    this.lastFrameSimTime = 0;
    /** @type {boolean} whether the animation of the simulation result is currently paused */
    this.isPaused = false;
    /** @type {WorldGraphics[]} the main simulation drawing utilities (potential from multiple perspectives) */
    this.graphicsManagers = [];
    /** @type {WorldGraphics[]} the simulation preview drawing utilities */
    this.previewManagers = [];
    /** @type {GraphCanvas[]} the graph drawing utilities */
    this.graphCanvases = [];
    /** @type {{time: number, bodies: ObjectSnapshot[]}[]} the captured simulation snapshots */
    this.snapshots = null;
    /** @type {number} frame rate of the snapshots in the snapshots array */
    this.snapshotFPS = 0;
    /** @type {number} actual number of seconds for which the simulation was run */
    this.simulationDuration = 0;
    /** @type {number} current speed at which the animation should be run */
    this.currentAnimationSpeed = 1;
    /** @type {HTMLDivElement|null} the progress bar used to display the simulation progress */
    this.progressBar = null;
    /** @type {HTMLSpanElement|null} the hint text associated to the progress bar */
    this.progressBarText = null;
    /** @type {HTMLDivElement|null} progress info panel */
    this.progressInfoPanel = null;
    /** @type {HTMLSpanElement|null} progress info text */
    this.progressInfoText = null;
    /** @type {HTMLInputElement|null} button for stopping the calculation */
    this.stopCalculationBtn = null;
    /** @type {boolean} whether the layout has already been switched to the simulation result layout */
    this.inSimResLayout = false;
    /** Scene geometry shared by the preview and playback panels. */
    this.barriers = [];
    /** @type {FallSimulationView|null} */
    this.fallSimulation = null;
  }

  /** Choose the panel direction and density using the current viewport. */
  updateViewportMode() {
    const stacked = window.innerWidth / window.innerHeight < 0.8;
    this.flexContainer.classList.toggle('split-horizontal', stacked);
    this.flexContainer.classList.toggle('split-vertical', !stacked);
    const compactHeight = stacked ? 1000 : 600;
    const minimalHeight = stacked ? 750 : 400;
    this.saveSpace = window.innerHeight <= minimalHeight ? 2 : window.innerHeight <= compactHeight ? 1 : 0;
    document.body.classList.toggle('save-space', this.saveSpace > 0);
  }

  /**
   * Adjust how many panels should be visible
   * @param {number} leftPanelNum the number of panels on the left side (not counting the topmost panel with information text)
   * @param {number} rightPanelNum the number of panels on the right side (not counting the topmost panel with playback controls)
   * @param {boolean} [resetStyle=false] wheter the CSS style of the left and right panels should be reset
   */
  adjustPanelNumber(leftPanelNum, rightPanelNum, resetStyle = false) {
    while (this.bodyPanels.length > leftPanelNum) {
      while (this.graphicsManagers.length > this.bodyPanels.length - 1)
        this.graphicsManagers.pop().destroy();
      this.leftPanel.removeChild(this.bodyPanels.pop());
    }
    while (this.bodyPanels.length < leftPanelNum) {
      this.bodyPanels.push(document.createElement('div'));
      const i = this.bodyPanels.length - 1;
      this.bodyPanels[i].classList.add('left-body');
      this.bodyPanels[i].setAttribute('id', `main-canvas-container-${i}`);
      this.bodyPanels[i].textContent = '…';
      this.leftPanel.appendChild(this.bodyPanels[i]);
    }
    while (this.rightSubpanels.length > rightPanelNum + 1) {
      while (this.graphCanvases.length > this.rightSubpanels.length - 2)
        this.graphCanvases.pop().destroy();
      this.rightPanel.removeChild(this.rightSubpanels.pop());
    }
    while (this.rightSubpanels.length < rightPanelNum + 1) {
      this.rightSubpanels.push(document.createElement('div'));
      const i = this.rightSubpanels.length - 1;
      this.rightSubpanels[i].classList.add('section');
      this.rightSubpanels[i].textContent = '…';
      this.rightPanel.appendChild(this.rightSubpanels[i]);
    }
    if (resetStyle) {
      for (let i = 0; i < this.bodyPanels.length; i++) {
        this.bodyPanels[i].style.overflow = 'visible';
        this.bodyPanels[i].style.justifyContent = 'center';
        this.bodyPanels[i].style.alignItems = 'center';
        this.bodyPanels[i].style.contain = 'none';
      }
      for (let i = 1; i < this.rightSubpanels.length; i++) {
        this.rightSubpanels[i].style.overflow = 'visible';
        this.rightSubpanels[i].style.justifyContent = 'center';
        this.rightSubpanels[i].style.alignItems = 'center';
        this.rightSubpanels[i].style.contain = 'none';
      }
    }
  }

  /**
   * Should be called after a window resize to adjust the panel number
   */
  updatePanelsAfterResize() {
    if (this.inSimResLayout) {
      if (this.saveSpace == 0) {
        if (this.bodyPanels.length != 2 || this.rightSubpanels.length != 4)
          this.adjustPanelNumber(2, 3);
      } else if (this.saveSpace == 1) {
        if (this.bodyPanels.length != 1 || this.rightSubpanels.length != 3)
          this.adjustPanelNumber(1, 2);
      } else {
        if (this.bodyPanels.length != 1 || this.rightSubpanels.length != 2)
          this.adjustPanelNumber(1, 1);
      }

      const graphTypes = ['forces', 'energy', 'positions', 'speed', 'force-elongation-hysteresis'];
      for (let i = 1 + this.graphCanvases.length; i < this.rightSubpanels.length; i++) {
        this.graphCanvases.push(
          new GraphCanvas(this.rightSubpanels[i], this.snapshots, graphTypes[(i-1) % graphTypes.length])
        );
        this.graphCanvases[i-1].currentTime = this.lastFrameSimTime;
        this.graphCanvases[i-1].draw();
      }
      const drawSnapshot = (this.graphicsManagers.length < this.bodyPanels.length);
      for (let i = this.graphicsManagers.length; i < this.bodyPanels.length; i++) {
        this.graphicsManagers.push(new WorldGraphics(this.bodyPanels[i], (i % 2 == 0), this.barriers));
      }
      if (drawSnapshot)
        this.drawSnapshotAtIndex(this.lastFrameDrawn);
    }
  }

  /**
   * Setup the layout used to allow the user to choose the simulation parameters
   * @param {object} [defaultSettings] an object containing the default values for all the inputs (useful if the user pre-loaded a configuration)
   */
  setupInitializationLayout(defaultSettings = {}) {
    this.showSetupPanels();
    new SimulationSetupWorkflow(this, defaultSettings);
  }

  /** Reattach the same forms after a host error so the release can be retried. */
  showSetupPanels() {
    this.adjustPanelNumber(1, 2, true);
    
    this.headPanel.textContent = 'Climbing fall simulation – Setup';
    this.rightSubpanels[0].textContent = 'Setup preview';
    for (let i = 1; i < this.rightSubpanels.length; i++) {
      this.previewManagers.push(new WorldGraphics(this.rightSubpanels[i], (i % 2 != 0), this.barriers));
    }
    this.bodyPanels[0].replaceChildren(this.setupMask);
    this.bodyPanels[0].style.overflow = 'auto';
    this.bodyPanels[0].style.justifyContent = 'start';
    this.bodyPanels[0].style.alignItems = 'start';
  }

  /** Show a validated recording without preparing a new release. */
  displaySavedResult(saved, {automatic = false, userName = null} = {}) {
    for (const manager of this.previewManagers.splice(0)) manager.destroy();
    this.fallSimulation = null;
    this.runSetup = null;
    this.setupPreview = null;
    this.setupMaskSettings = saved.configuration;
    this.barriers.splice(0, this.barriers.length, ...saved.barriers);
    this.setupSimulationRunningLayout();
    this.simulationDuration = saved.duration;
    this.recording = saved.recording;
    this.simResAutoSaved = automatic;
    this.simResUserSaved = userName;
    const status = saved.outcome ? 'Simulation ' + saved.outcome + ' at' : 'Recording loaded through';
    const reason = saved.reason ? '. ' + saved.reason : '';
    this.progressInfoText.textContent = `${status} ${numToStr(saved.duration, 2, 11)} s${reason}`;
    this.showWeights(saved.summary);
    this.setupSimulationResultLoop(saved.result, saved.fps, saved.summary);
  }

  /** A recording may have geometry without any mass or gravity metadata. */
  showWeights({gravityOnClimber, gravityOnBelayer}) {
    const weight = value => Number.isFinite(value) ? numToUnitStr(value, 'N', 2) : '—';
    document.getElementById('gravity-force-climber').textContent = weight(gravityOnClimber);
    document.getElementById('gravity-force-belayer').textContent = weight(gravityOnBelayer);
  }

  /**
   * Prepare the scene, then optionally run the fall.
   * @param {boolean} [startSimulation=true] whether to start the simulation. If set to false, only the simulation objects are set up
   * @param {ClimbingFallSetup} [settings] complete configuration, including temporary preview defaults
   */
  prepareAndStartSimulation(startSimulation = true, settings = this.setupMaskSettings) {
    this.setupPreview ??= new FallSetupPreview();
    const fall = this.setupPreview.prepare(settings);
    this.fallSimulation = fall;
    this.barriers.splice(0, this.barriers.length, ...fall.barriers);

    this.showWeights(fall.summary);
    
    if (startSimulation) {
      const setup = this.setupPreview;
      const engine = settings['simulation-engine'] ?? 'javascript';
      if (setup.powerLaw && engine === 'javascript') {
        document.getElementById('engine-status').textContent = 'Choose a Rust engine to run the fitted power-law rope.';
        return;
      }
      let scenario;
      if (engine !== 'javascript') {
        try { scenario = setup.spatialScenario(); } catch (error) {
          document.getElementById('engine-status').textContent = error.message;
          return;
        }
      }
      // The runner now owns this mutable world. A later setup starts fresh.
      this.setupPreview = null;
      for (const pm of this.previewManagers.splice(0))
        pm.destroy();
      this.setupSimulationRunningLayout();
      const preparing = setup.input.settleSeconds ? 'Letting the rope settle before release…' : '';
      if (preparing) this.progressInfoText.textContent = preparing;
      fall.run((progPercent, progTime) => {
        if (this.progressBar !== null)
          this.progressBar.style.width = `${progPercent}%`;
        if (this.progressBarText !== null)
          this.progressBarText.textContent = `${numToStr(progPercent, 2, 5)} %`;
        if (this.progressInfoText !== null)
          this.progressInfoText.textContent = preparing && progTime === 0 ? preparing :
            `Progress: ${numToStr(progPercent, 2, 5)} %, currently at time ${numToStr(progTime, 2, 11)} s`;
      }, (completed, simTime, snapshots, failure, spatial) => {
        this.simulationDuration = simTime;
        // The setup still describes the requested run, even after Stop.
        // The record distinguishes that duration from the last solver step.
        const metadata = spatial
          ? {...spatial, rerun: {feature: 'fall-scenario-v' + scenario.version, input: scenario}}
          : javascriptRecording(setup, snapshots, simTime, completed);
        this.recording = ReplayExport.fromRun(settings, snapshots, metadata);
        // Save asynchronously. Storage errors must never discard playback.
        this.simResAutoSaved = undefined;
        /** @type {string|null} the name given to the simulation by the user for saving it, or null if the user didn't save it yet */
        this.simResUserSaved = null;
        
        const outcome = failure ? 'failed' : completed ? 'completed' : 'stopped';
        this.progressInfoText.textContent = `Simulation ${outcome} at ${numToStr(simTime, 2, 11)} s${failure ? '. '+failure : ''}`;
        this.setupSimulationResultLoop(snapshots, fall.frameRate, fall.summary);
      }, engine, scenario).catch(error => {
        this.setupPreview = setup;
        this.showSetupPanels();
        this.prepareAndStartSimulation(false, settings);
        const preview = this.fallSimulation.preview();
        for (const manager of this.previewManagers) manager.drawSnapshot(preview, 0);
        document.getElementById('engine-status').textContent = `Simulation could not finish. ${error.message}`;
      });
    }
  }

  /**
   * Setup the layout to show information about the currently running simulation
   */
  setupSimulationRunningLayout() {
    this.adjustPanelNumber(1, 1, true);

    this.headPanel.textContent = 'Climbing fall simulation';
    this.progressInfoPanel = document.createElement('div');
    this.headPanel.appendChild(this.progressInfoPanel);
    this.progressInfoText = document.createElement('span');
    this.progressInfoText.setAttribute('id', 'pinfo-text');
    this.progressInfoText.textContent = 'Please wait…';
    this.headPanel.appendChild(this.progressInfoText);
    const space = document.createElement('span');
    space.textContent = ' ';
    this.headPanel.appendChild(space);
    this.stopCalculationBtn = document.createElement('input');
    this.stopCalculationBtn.setAttribute('type', 'button');
    this.stopCalculationBtn.setAttribute('value', 'Stop');
    this.stopCalculationBtn.addEventListener('click', () => {
      this.stopCalculationBtn.disabled = true;
      this.stopCalculationBtn.value = 'Stopping…';
      this.fallSimulation?.stop();
    });
    this.headPanel.appendChild(this.stopCalculationBtn);

    this.rightSubpanels[0].textContent = 'Simulation running…';
    const infoTextDiv = document.createElement('div');
    infoTextDiv.style.width = '50%';
    infoTextDiv.textContent = 'You may stop the simulation at any time with the [Stop] button on the upper left to view partial simulation results. Simulation results will be displayed here automatically once the simulation is complete.'; // TODO: If the simulation progress is very slow, you might also want to consider loading one of the precalculated scenarios instead.';
    this.rightSubpanels[1].replaceChildren(infoTextDiv);

    this.bodyPanels[0].replaceChildren();
    const hintText = document.createElement('div');
    hintText.textContent = 'Simulation progress: ';
    this.progressBarText = document.createElement('span');
    this.progressBarText.textContent = '0 %';
    hintText.appendChild(this.progressBarText);
    hintText.style.textAlign = 'center';
    hintText.style.marginBlock = '1em';
    this.bodyPanels[0].appendChild(hintText);

    const progrBar = document.createElement('div');
    progrBar.classList.add('progress-bar-outer');
    progrBar.style.width = '50%';
    this.progressBar = document.createElement('div');
    this.progressBar.classList.add('progress-bar-inner');
    this.progressBar.style.width = '0%';
    progrBar.appendChild(this.progressBar);
    this.bodyPanels[0].appendChild(progrBar);
  }

  /**
   * Setup the layout to show the simulation results
   */
  setupSimulationResultLayout() {
    this.headPanel.removeChild(this.stopCalculationBtn);
    if (this.saveSpace == 0)
      this.adjustPanelNumber(2, 3, true);
    else if (this.saveSpace == 1)
      this.adjustPanelNumber(1, 2, true);
    else
      this.adjustPanelNumber(1, 1, true);

    this.previousFrameBtn = createIconButton('previous', 'Jump to previous frame', () => this.stepPlayback(-1));
    this.nextFrameBtn = createIconButton('next', 'Jump to next frame', () => this.stepPlayback(1));
    this.playPauseBtn = createIconButton('pause', 'Play / pause', () => {
      this.isPaused = !this.isPaused;
      this.playPauseBtn.replaceChildren(createIcon(this.isPaused ? 'play' : 'pause'));
      if (!this.isPaused) {
        this.lastFrameGlobTime = Date.now() / 1000;
        window.requestAnimationFrame(() => this.playInLoop());
      }
    });

    const speeds = {'1': 1, '1/2': 0.5, '1/4': 0.25, '1/8': 0.125};
    this.selectPlaybackSpeed = document.createElement('select');
    this.selectPlaybackSpeed.title = 'Select playback speed';
    this.selectPlaybackSpeed.classList.add('size-to-icon-button');
    for (const [value, speed] of Object.entries(speeds))
      this.selectPlaybackSpeed.add(new Option(`${speed}×`, value, value === '1'));
    this.selectPlaybackSpeed.addEventListener('change', () => {
      if (this.selectPlaybackSpeed.value in speeds)
        this.currentAnimationSpeed = speeds[this.selectPlaybackSpeed.value];
    });

    this.playbackControls = document.createElement('span');
    this.playbackControls.classList.add('playback-controls');
    this.playbackControls.append(this.previousFrameBtn, this.playPauseBtn, this.selectPlaybackSpeed, this.nextFrameBtn);

    this.saveBtn = createIconButton('download', 'Download .fallcap recording');
    this.settingsBtn = createIconButton('settings', 'Settings & Menu', () => {
      this.simulationMenu.style.display = 'block';
    });
    document.getElementById('close-menu').addEventListener('click', () => {
      this.simulationMenu.style.display = 'none';
    });
    initializeMenu(this);
    const space = document.createElement('span');
    space.style.display = 'inline-block';
    space.style.width = '0.5em';
    this.playbackControls.append(space, this.saveBtn, this.settingsBtn);
    this.rightSubpanels[0].replaceChildren(this.playbackControls);

    const graphTypes = ['forces', 'energy', 'positions', 'speed', 'force-elongation-hysteresis'];
    for (let i = 1; i < this.rightSubpanels.length; i++) {
      this.graphCanvases.push(
        new GraphCanvas(this.rightSubpanels[i], this.snapshots, graphTypes[(i-1) % graphTypes.length])
      );
    }
    
    for (let i = 0; i < this.bodyPanels.length; i++) {
      this.graphicsManagers.push(new WorldGraphics(this.bodyPanels[i], (i % 2 == 0), this.barriers));
    }

    this.inSimResLayout = true;
  }

  /**
   * Start the loop playing the simulation results
   * @param {{time: number, bodies: ObjectSnapshot[]}[]} snapshots array with the captured snapshots
   * @param {number} FPS the frame rate of the snapshots
   * @param {{fallFactor?: number}} summary setup statistics, when available
   */
  setupSimulationResultLoop(snapshots, FPS, summary) {
    this.snapshots = snapshots;
    this.snapshotFPS = FPS;
    this.setupSimulationResultLayout();
    
    updateResultStatistics(this.snapshots[this.snapshots.length - 1]);
    document.getElementById('fall-factor').textContent = Number.isFinite(summary.fallFactor) ? numToStr(summary.fallFactor) : '—';

    this.lastFrameGlobTime = Date.now() / 1000;
    this.lastFrameSimTime = snapshots[0].time;
    if (snapshots.length === 1) {
      // Stop can arrive before the first capture interval has elapsed.
      this.isPaused = true;
      this.playPauseBtn.disabled = true;
      this.playPauseBtn.replaceChildren(createIcon('play'));
      this.drawSnapshotAtIndex(0);
      return;
    }
    window.requestAnimationFrame(() => this.playInLoop());
  }

  /** Pause and move one captured frame, wrapping at either end. */
  stepPlayback(direction) {
    this.isPaused = true;
    this.playPauseBtn.replaceChildren(createIcon('play'));
    const count = this.snapshots.length;
    this.lastFrameDrawn = (this.lastFrameDrawn + count + direction) % count;
    this.lastFrameSimTime = this.snapshots[this.lastFrameDrawn].time;
    this.drawSnapshotAtIndex(this.lastFrameDrawn);
  }

  /**
   * Animate the simulation results in a loop
   */
  playInLoop() {
    if (this.isPaused) return;
    const currentGlobalTime = Date.now() / 1000;
    const start = this.snapshots[0].time;
    const elapsed = (currentGlobalTime - this.lastFrameGlobTime) * this.currentAnimationSpeed;
    const currentSimulationTime = start + (this.lastFrameSimTime - start + elapsed) % (this.simulationDuration - start);
    const currentSnapshotIndex = this.findPlaybackFrame(currentSimulationTime);
    this.drawSnapshotAtIndex(currentSnapshotIndex);
    this.lastFrameDrawn = currentSnapshotIndex;
    this.lastFrameGlobTime = currentGlobalTime;
    this.lastFrameSimTime = currentSimulationTime;
    window.requestAnimationFrame(() => this.playInLoop());
  }

  /** Find the nearest captured frame, using the desired capture rate as a first guess. */
  findPlaybackFrame(time) {
    const count = this.snapshots.length;
    const guess = Math.min(count - 1, Math.max(0, Math.round((time - this.snapshots[0].time) * this.snapshotFPS)));
    const distance = index => Math.abs(this.snapshots[index].time - time);
    const guessDistance = distance(guess);
    const closerNeighbor = distance((guess + 1) % count) < guessDistance ||
      distance((guess + count - 1) % count) < guessDistance;
    if (!closerNeighbor) return guess;

    // Sampling follows the integration steps, so actual timestamps may drift
    // from the nominal capture rate. Search the half containing the target.
    const guessIsEarlier = this.snapshots[guess].time < time;
    let low = guessIsEarlier ? guess : 0;
    let high = guessIsEarlier ? count - 1 : guess;
    while (high - low > 1) {
      const middle = Math.ceil((low + high) / 2);
      if (this.snapshots[middle].time < time) low = middle;
      else high = middle;
    }
    return distance(low) < distance(high) ? low : high;
  }

  /**
   * Draw the snapshot at a given index
   * @param {number} idx the snapshot index
   */
  drawSnapshotAtIndex(idx) {
    const cSnapshot = this.snapshots[idx];
    document.getElementById('menu-stats-time').textContent = `${numToStr(cSnapshot.time, 2, 5, 2, true)} s`;
    updateResultStatistics(cSnapshot, true);
    for (const graphicsManager of this.graphicsManagers)
      graphicsManager.drawSnapshot(cSnapshot.bodies, cSnapshot.time);
    for (const graphCan of this.graphCanvases) {
      graphCan.currentTime = cSnapshot.time;
      graphCan.draw();
    }
  }
}
