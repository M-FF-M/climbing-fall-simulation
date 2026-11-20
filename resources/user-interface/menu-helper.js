
/**
 * Initialize the menu functions
 * @param {FallSimulationLayout} layoutManager the layout manager
 */
function initializeMenu(layoutManager) {
  document.getElementById('change-views').addEventListener('click', () => showViewSelectors(layoutManager));

  if (layoutManager.simResAutoSaved)
    document.getElementById('saved-automatically').textContent = 'This simulation has been saved automatically. However, note that only three automatically saved simulation results are stored at any time.';
  else {
    if (layoutManager.simResUserSaved === null || typeof layoutManager.simResUserSaved === 'undefined')
      document.getElementById('saved-automatically').textContent = 'This simulation has not been saved automatically (either due to the large amount of generated data, or because you loaded it from disk). You can save it manually.';
    else
      document.getElementById('saved-automatically').textContent = 'This simulation has not been saved automatically, but it has already been saved manually.';
  }

  document.getElementById('save-on-disk').addEventListener('click', () => {
    SimulationStorageManager.saveResultAsFile(layoutManager.setupMaskSettings, layoutManager.snapshots);
  });

  if (layoutManager.simResUserSaved === null || typeof layoutManager.simResUserSaved === 'undefined')
    document.getElementById('save-in-browser-hint').textContent = 'This simulation has not yet been saved manually in the browser.';
  else
    document.getElementById('save-in-browser-hint').textContent = `This simulation has been saved in the browser under the name ${layoutManager.simResUserSaved}.`;

  document.getElementById('save-in-browser').addEventListener('click', () => {
    if (document.getElementById('save-in-browser-name').value !== '') {
      if (SimulationStorageManager.saveResultInBrowser(document.getElementById('save-in-browser-name').value, layoutManager.setupMaskSettings, layoutManager.snapshots))
        document.getElementById('save-in-browser-hint').textContent = `This simulation has been saved in the browser under the name ${document.getElementById('save-in-browser-name').value}.`;
      else
        document.getElementById('save-in-browser-hint').textContent = 'Saving failed. This is probably due to the storage limit (set by the browser) being exceeded. Try saving the result on your disk instead.';
    } else {
      alert('Please enter a name for saving (so that you can later identify the simulation again).');
    }
  });

  document.getElementById('menu-version').textContent = `v${GLOBALS.version} from ${GLOBALS.versionDate}`;
}
/** Create a Material Symbols button with a tooltip and optional click handler. */
function createIconButton(icon, title, onClick) {
  const button = document.createElement('button');
  button.type = 'button';
  button.classList.add('material-symbols-outlined', 'icon-button');
  button.textContent = icon;
  button.title = title;
  if (onClick) button.addEventListener('click', onClick);
  return button;
}

/** Fill one column of the statistics table using the same measurements and units. */
function updateResultStatistics(snapshot, running = false) {
  const suffix = running ? '-running' : '';
  const write = (id, value) => {
    document.getElementById(id + suffix).textContent = value;
  };
  const force = value => numToUnitStr(value, 'N', 2);
  for (const {name, runningMaxima: peaks} of snapshot.bodies) {
    if (!peaks) continue;
    if (name === 'rope') {
      write('peak-impact-climber', force(peaks.climberStretching));
      write('peak-impact-belayer', force(peaks.belayerStretching));
      write('peak-rope-elongation', numToStr(peaks.relativeElongation * 100) + ' %');
      continue;
    }
    if (name !== 'climber' && name !== 'belayer' && name !== 'quickdraw') continue;
    const role = name === 'quickdraw' ? 'draw' : name;
    write('peak-force-' + role, force(peaks.force));
    if (role !== 'draw') write('peak-speed-' + role, numToUnitStr(peaks.speed * 3600, 'm/h', 2));
    if (!running && Object.prototype.hasOwnProperty.call(peaks, 'forceAvgWindow')) {
      document.getElementById(`peak-force-${role}-hint`).textContent =
        ` (averaged over ${numToUnitStr(peaks.forceAvgWindow, 's', 1)})`;
    }
  }
}


/** Overlay a selector on each panel until the user confirms the view selection. */
function showViewSelectors(layout) {
  layout.simulationMenu.style.display = 'none';
  const confirmSelection = document.createElement('button');
  confirmSelection.textContent = 'Confirm view selection';
  layout.rightSubpanels[0].replaceChildren(confirmSelection);

  layout.graphCanvases.forEach((graph, index) => {
    const select = document.createElement('select');
    for (const [value, {legend}] of Object.entries(GRAPH_PROPERTIES))
      select.add(new Option(legend.replace(/:$/, ''), value, false, graph.graphType === value));
    select.addEventListener('change', () => {
      if (select.value === layout.graphCanvases[index].graphType) return;
      layout.graphCanvases[index].destroy();
      const replacement = new GraphCanvas(layout.rightSubpanels[index + 1], layout.snapshots, select.value);
      layout.graphCanvases[index] = replacement;
      replacement.currentTime = layout.lastFrameSimTime;
      replacement.draw();
      replacement.can.showOverlay(select);
    });
    graph.can.showOverlay(select);
  });

  layout.graphicsManagers.forEach((graphics, index) => {
    const select = document.createElement('select');
    select.add(new Option('side view', 'true', false, graphics.xyProjectionMode));
    select.add(new Option('frontal view', 'false', false, !graphics.xyProjectionMode));
    select.addEventListener('change', () => {
      const sideView = select.value === 'true';
      if (sideView === layout.graphicsManagers[index].xyProjectionMode) return;
      layout.graphicsManagers[index].destroy();
      const replacement = new WorldGraphics(layout.bodyPanels[index], sideView, layout.barriers);
      layout.graphicsManagers[index] = replacement;
      layout.drawSnapshotAtIndex(layout.lastFrameDrawn);
      replacement.can.showOverlay(select);
    });
    graphics.can.showOverlay(select);
  });

  confirmSelection.addEventListener('click', () => {
    for (const view of [...layout.graphCanvases, ...layout.graphicsManagers])
      view.can.hideOverlay();
    layout.rightSubpanels[0].replaceChildren(layout.playbackControls);
  });
}
