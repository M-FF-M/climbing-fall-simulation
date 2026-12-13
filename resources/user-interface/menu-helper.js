
/**
 * Initialize the menu functions
 * @param {FallSimulationLayout} layoutManager the layout manager
 */
function initializeMenu(layoutManager) {
  document.getElementById('change-views').addEventListener('click', () => showViewSelectors(layoutManager));

  initializeRecordingControls(layoutManager);

  document.getElementById('menu-version').textContent = `v${GLOBALS.version} from ${GLOBALS.versionDate}`;
}

/** New runs start one automatic save. Merely viewing an existing recording
 * leaves both lists untouched, even if its format is now superseded.
 */
function initializeRecordingControls(layout) {
  const {recording} = layout;
  // Only a run submitted here has all the editable controls, including
  // the SLS input method. A replay may contain just playback geometry.
  const setup = document.getElementById('download-run-setup');
  setup.hidden = !layout.runSetup;
  if (layout.runSetup)
    setup.addEventListener('click', () => SimulationStorageManager.saveSetup(layout.runSetup));
  const automatic = document.getElementById('saved-automatically');
  const autoSaved = 'Saved automatically. The browser keeps the three most recent automatic saves.';
  if (layout.simResAutoSaved === undefined) {
    automatic.textContent = 'Saving recording…';
    SimulationStorageManager.autoSaveResult(recording).then(saved => {
      layout.simResAutoSaved = saved;
      automatic.textContent = saved ? autoSaved : 'The recording exceeds the automatic save limit or available browser space. You can download it instead.';
    }).catch(error => {
      layout.simResAutoSaved = false;
      automatic.textContent = 'Automatic save failed. ' + error.message;
    });
  } else {
    automatic.textContent = layout.simResAutoSaved ? autoSaved : 'Opened a saved recording.';
  }

  const disk = document.getElementById('save-on-disk');
  async function download() {
    disk.disabled = layout.saveBtn.disabled = true;
    try {
      await SimulationStorageManager.saveResultAsFile(recording);
    } catch (error) {
      alert('Could not download the recording. ' + error.message);
    } finally {
      disk.disabled = layout.saveBtn.disabled = false;
    }
  }
  disk.addEventListener('click', download);
  layout.saveBtn.addEventListener('click', download);

  const save = document.getElementById('save-in-browser');
  const hint = document.getElementById('save-in-browser-hint');
  const savedAs = name => 'Saved in the browser under the name ' + name + '.';
  hint.textContent = layout.simResUserSaved == null ? 'You can save a named copy in this browser.' : savedAs(layout.simResUserSaved);
  save.addEventListener('click', async () => {
    const name = document.getElementById('save-in-browser-name').value;
    if (name === '') return alert('Please enter a name for this recording.');
    save.disabled = true;
    hint.textContent = 'Saving recording…';
    try {
      if (await SimulationStorageManager.saveResultInBrowser(name, recording)) {
        layout.simResUserSaved = name;
        hint.textContent = savedAs(name);
      } else {
        hint.textContent = 'Saving failed. Browser storage may be full. Try downloading the recording instead.';
      }
    } catch (error) {
      hint.textContent = 'Saving failed. ' + error.message;
    } finally {
      save.disabled = false;
    }
  });
}
/** Use the same embedded symbols as the static setup form, even on file URLs. */
function createIcon(name) {
  const svg = document.createElementNS('http://www.w3.org/2000/svg', 'svg');
  svg.classList.add('icon');
  svg.setAttribute('aria-hidden', 'true');
  const use = document.createElementNS(svg.namespaceURI, 'use');
  use.setAttribute('href', '#icon-' + name);
  svg.appendChild(use);
  return svg;
}

/** Give each icon button a readable name independent of its graphic. */
function createIconButton(icon, title, onClick) {
  const button = document.createElement('button');
  button.type = 'button';
  button.classList.add('icon-button');
  button.appendChild(createIcon(icon));
  button.setAttribute('aria-label', title);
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
  // Recorded channels are optional. A missing measurement is distinct from zero.
  const force = value => Number.isFinite(value) ? numToUnitStr(value, 'N', 2) : '—';
  // The result layout is reused for other recordings. Rebuild the variable
  // rows only when loading a result, then update just the running column.
  const drawRow = document.getElementById('peak-force-draw').closest('tr');
  if (!running) {
    drawRow.parentElement.querySelectorAll('.bolt-statistic').forEach(row => row.remove());
    drawRow.hidden = !snapshot.bodies.some(b => b.name === 'quickdraw' && b.runningMaxima);
  }
  let after = drawRow;
  let boltNumber = 0;
  for (const body of snapshot.bodies) {
    const {name, runningMaxima: peaks} = body;
    if (!peaks) continue;
    if (name === 'bolt') {
      const label = boltLabel(body, ++boltNumber);
      const id = 'peak-force-bolt-' + boltNumber;
      if (!running) {
        const row = document.createElement('tr');
        row.className = 'bolt-statistic';
        const window = Number.isFinite(peaks.forceAvgWindow)
          ? ' (averaged over ' + numToUnitStr(peaks.forceAvgWindow, 's', 1) + ')' : '';
        row.insertCell().textContent = 'Peak load on ' + label + window;
        row.insertCell().id = id;
        row.insertCell().id = id + '-running';
        after.after(row);
        after = row;
      }
      const cell = document.getElementById(id + suffix);
      if (cell) cell.textContent = force(peaks.force);
      continue;
    }
    if (name === 'rope') {
      write('peak-impact-climber', force(peaks.climberStretching));
      write('peak-impact-belayer', force(peaks.belayerStretching));
      write('peak-rope-elongation', Number.isFinite(peaks.relativeElongation) ? numToStr(peaks.relativeElongation * 100) + ' %' : '—');
      continue;
    }
    if (name !== 'climber' && name !== 'belayer' && name !== 'quickdraw') continue;
    const role = name === 'quickdraw' ? 'draw' : name;
    write('peak-force-' + role, force(peaks.force));
    if (role !== 'draw') write('peak-speed-' + role, Number.isFinite(peaks.speed) ? numToUnitStr(peaks.speed * 3600, 'm/h', 2) : '—');
    if (!running && Number.isFinite(peaks.forceAvgWindow)) {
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
