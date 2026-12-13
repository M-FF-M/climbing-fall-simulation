
/** Rust keeps the route index even when only some draws have slings.
 * Legacy JavaScript IDs are allocation counters, so use route order there.
 */
function boltLabel(body, ordinal) {
  if (body.id === 'bolt:belayer') return 'belayer bolt';
  const index = /^bolt:(\d+)$/.exec(body.id);
  return 'bolt ' + (index ? Number(index[1]) + 1 : ordinal);
}

const BOLT_COLORS = [
  new Color(90, 85, 178), new Color(186, 64, 136), new Color(25, 132, 165),
  new Color(165, 104, 35), new Color(112, 78, 123), new Color(46, 147, 120)
];

const GRAPH_PROPERTIES = {
  'forces' : {
    property: 'forces',
    subProperties: ['current', 'average'],
    unit: 'N',
    legend: 'Forces:'
  },
  'positions' : {
    property: 'visibleState',
    subProperties: ['position'],
    unit: 'm',
    legend: 'Heights:'
  },
  'energy' : {
    property: 'energy',
    subProperties: ['kinetic', 'potential', 'elastic', 'overall'],
    unit: 'J',
    legend: 'Energy:'
  },
  'speed' : {
    property: 'speed',
    subProperties: ['current'],
    unit: 'm/s',
    legend: 'Speeds:'
  },
  'force-elongation-hysteresis' : {
    property: ['visibleState', 'forces'],
    subProperties: ['elongation', 'climberStretching'],
    unit: ['m', 'N'],
    legend: 'Force vs. elongation:'
  }
};

/**
 * A canvas for drawing graphs
 */
class GraphCanvas {
  /**
   * Create a new object responsible for drawing graphs
   * @param {HTMLElement} boundingElement an element into which the graphs should be drawn
   * @param {{time: number, bodies: ObjectSnapshot[]}[]} snapshots the object snapshots from which the graph should be generated
   * @param {'forces'|'positions'|'energy'|'speed'|'force-elongation-hysteresis'} [type] the type of graph to draw
   */
  constructor(boundingElement, snapshots, type = 'forces') {
    boundingElement.replaceChildren();
    boundingElement.style.display = 'flex';
    boundingElement.style.flexDirection = 'column';
    /** @type {HTMLDivElement} the container for the canvas onto which the graph will be drawn */
    this.canvasContainer = document.createElement('div');
    this.canvasContainer.style.flex = '1 1 auto';
    this.canvasContainer.style.width = '100%';
    boundingElement.appendChild(this.canvasContainer);
    /** @type {HTMLDivElement} the container for the graph's legend */
    this.legendContainer = document.createElement('div');
    this.legendContainer.style.flex = '0 0 auto';
    this.legendContainer.style.padding = '0.5em';
    this.legendContainer.textContent = GRAPH_PROPERTIES[type].legend;
    this.legendContainer.style.textAlign = 'center';
    boundingElement.appendChild(this.legendContainer);
    /** @type {ZoomableCanvas} the zoomable canvas onto which to draw */
    this.can = new ZoomableCanvas(this.canvasContainer, () => this.canvasChange())
    /** @type {number} the width of the canvas in pixels (change only using the canvasChange method!) */
    this.width = 0;
    /** @type {number} the height of the canvas in pixels (change only using the canvasChange method!) */
    this.height = 0;
    /** @type {number} the time which should be highlighted in the graph */
    this.currentTime = 0;
    /** @type {number} the scale of the x-axis (units to canvas pixels, without zoom) */
    this.scaleX = 0;
    /** @type {number} the scale of the y-axis (units to canvas pixels, without zoom) */
    this.scaleY = 0;
    /** @type {number} origin in the x-direction in pixels */
    this.xOrigin = 0;
    /** @type {number} origin in the y-direction in pixels */
    this.yOrigin = 0;
    /** @type {{time: number, bodies: ObjectSnapshot[]}[]} the object snapshots from which the graph should be generated */
    this.snapshots = snapshots;
    /** @type {number} minimal value of the x-axis */
    this.minX = Infinity;
    /** @type {number} maximal value of the x-axis */
    this.maxX = -Infinity;
    /** @type {number} minimal time value (only used if time is not on the x-axis already) */
    this.minT = Infinity;
    /** @type {number} maximal time value (only used if time is not on the x-axis already) */
    this.maxT = -Infinity;
    /** @type {number} minimal value of the y-axis */
    this.minY = Infinity;
    /** @type {number} maximal value of the y-axis */
    this.maxY = -Infinity;
    /** @type {{color: Color, name: string, hidden: boolean, lines: string[], coordinates: [number, number][][]}[]} the graphs to plot */
    this.graphs = [];
    // The drawing order can change when a body appears or leaves the scene.
    // Keep each trace attached to its recorded ID across those changes.
    this.graphById = new Map();
    /** @type {'forces'|'positions'|'energy'|'speed'|'force-elongation-hysteresis'} the type of the displayed graph */
    this.graphType = type;
    /** @type {boolean} whether to show what the different line types in the graph mean */
    this.showLineTypeLegend = false;
    /** @type {number} force averaging window in seconds */
    this.forceAvgWindow = 0;
    const definition = GRAPH_PROPERTIES[type];
    if (typeof definition.property === 'string')
      this.buildTimeSeries(definition);
    else if (Array.isArray(definition.property) && definition.property.length === 2)
      this.buildHysteresisSeries(definition);
    else
      throw Error(`GraphCanvas: unsupported property for graph type '${type}'.`);

    // A replay can omit a channel, contain only the release, or have a
    // constant value throughout. Give the grid a finite range in each case.
    if (this.minX === Infinity) { this.minX = 0; this.maxX = 1; }
    if (this.minY === Infinity) { this.minY = 0; this.maxY = 1; }
    if (this.minX === this.maxX) { this.minX -= 0.5; this.maxX += 0.5; }
    if (this.minY === this.maxY) { this.minY -= 0.5; this.maxY += 0.5; }
    if (type === 'forces' || type === 'energy') this.addLineTypeLegend();
  }

  /** Append an ordered point to the line for one property of one body. */
  addPoint(id, name, color, property, coordinates) {
    let graph = this.graphById.get(id);
    if (!graph) {
      graph = {name, color, hidden: false, lines: [], coordinates: []};
      this.graphById.set(id, graph);
      this.graphs.push(graph);
    }
    let line = graph.lines.indexOf(property);
    if (line === -1) {
      line = graph.lines.length;
      graph.lines.push(property);
      graph.coordinates.push([]);
    }
    graph.coordinates[line].push(coordinates);
  }

  /** Build points for graphs with time on the horizontal axis. */
  buildTimeSeries({property, subProperties, unit}) {
    const energyGraph = this.graphType === 'energy';
    const aggregateColor = RAINBOW_COLORS[RAINBOW_COLORS.length - 1];
    const speedFactor = unit === 'm/s' ? 3600 : 1;
    const legendEntries = new Map();
    this.snapshots.forEach(({time, bodies}) => {
      this.minX = Math.min(this.minX, time);
      this.maxX = Math.max(this.maxX, time);
      const totalEnergy = {};
      if (energyGraph) {
        for (const key of subProperties) totalEnergy[key] = 0;
      }

      let boltNumber = 0;
      const forces = this.graphType === 'forces';
      bodies.forEach((body, bodyIndex) => {
        const values = body[property];
        if (!values || typeof values !== 'object') return;
        // A modern Rust recording contains both ends of this measurement.
        // Retain a legacy sling trace when no paired bolt load was saved.
        if (forces && body.name === 'sling' && /^sling:/.test(body.id) &&
            bodies.some(b => b.id === body.id.replace(/^sling:/, 'bolt:') && b.forces)) return;
        const bolt = forces && body.name === 'bolt';
        const color = bolt ? BOLT_COLORS[boltNumber % BOLT_COLORS.length] : body.visibleState.color;
        let label = body.name;
        if (bolt) {
          label = boltLabel(body, ++boltNumber);
          if (Number.isFinite(values.averageWindow))
            label += ' (' + numToUnitStr(values.averageWindow, 's', 1) + ')';
        }
        const id = body.id ?? bodyIndex;
        const firstPoint = !this.graphById.has(id);
        for (const key of subProperties) {
          // A single-step constraint force depends on step size and may
          // dwarf every other trace. Plot the same mean as the peak table.
          if (bolt && key === 'current' && Number.isFinite(values.average)) continue;
          const value = values[key];
          if (Number.isFinite(value)) {
            // Plot the force average at the center of its measurement window.
            const averagedForce = this.graphType === 'forces' && key === 'average' &&
              typeof values.averageWindow === 'number';
            const timeShift = averagedForce ? values.averageWindow / 2 : 0;
            if (averagedForce) this.forceAvgWindow = values.averageWindow;
            this.minY = Math.min(this.minY, value);
            this.maxY = Math.max(this.maxY, value * speedFactor);
            this.addPoint(id, label, color, key, [time - timeShift, value * speedFactor]);
            if (energyGraph) totalEnergy[key] += value;
          } else if (key === 'position' && Array.isArray(value) && Number.isFinite(value[1])) {
            const height = value[1];
            this.minY = Math.min(this.minY, height);
            this.maxY = Math.max(this.maxY, height);
            this.addPoint(id, body.name, color, key, [time, height]);
          }
        }
        if (firstPoint && this.graphById.has(id)) {
          if (bolt) this.addLegend(label, color.toString());
          else this.addBodyLegend(body, legendEntries);
        }
      });

      if (energyGraph && bodies.some(body => body.energy)) {
        // The null key is reserved for the aggregate, outside the body IDs.
        if (!this.graphById.has(null)) this.addLegend('entire system', aggregateColor.toString());
        for (const key of subProperties) {
          this.addPoint(null, 'entire system', aggregateColor, key, [time, totalEnergy[key]]);
          this.maxY = Math.max(this.maxY, totalEnergy[key]);
        }
      }
    });
  }

  /** Build a force–elongation path, retaining time for its color gradient. */
  buildHysteresisSeries({property: [xGroup, yGroup], subProperties: [xKey, yKey]}) {
    const legendEntries = new Map();
    const line = `${xKey}_${yKey}`;
    this.snapshots.forEach(({time, bodies}) => {
      this.minT = Math.min(this.minT, time);
      this.maxT = Math.max(this.maxT, time);
      bodies.forEach((body, index) => {
        const xValue = body[xGroup]?.[xKey];
        const yValue = body[yGroup]?.[yKey];
        const x = Array.isArray(xValue) ? xValue[1] : xValue;
        const y = Array.isArray(yValue) ? yValue[1] : yValue;
        if (!Number.isFinite(x) || !Number.isFinite(y)) return;
        this.minX = Math.min(this.minX, x);
        this.maxX = Math.max(this.maxX, x);
        this.minY = Math.min(this.minY, y);
        this.maxY = Math.max(this.maxY, y);
        const id = body.id ?? index;
        if (!this.graphById.has(id)) this.addBodyLegend(body, legendEntries, true);
        this.addPoint(id, body.name, body.visibleState.color, line, [x, y, time]);
      });
    });
  }

  /** Add one legend entry per combination of color and body name. */
  addBodyLegend(body, entries, rainbow = false) {
    const color = body.visibleState.color?.toString() ?? 'black';
    if (!entries.has(color)) entries.set(color, new Set());
    const names = entries.get(color);
    if (names.has(body.name)) return;
    names.add(body.name);
    this.addLegend(body.name, color, rainbow);
  }

  addLegend(name, color, rainbow = false) {
    const legend = document.createElement('span');
    legend.classList.add('legend-box');
    const dot = document.createElement('span');
    dot.classList.add('legend-color-dot');
    if (rainbow) dot.classList.add('rainbow-gradient');
    else dot.style.backgroundColor = color;
    const label = document.createElement('span');
    label.textContent = name;
    legend.append(dot, label);
    legend.title = 'Click to hide plot';
    legend.addEventListener('click', () => {
      let hidden = false;
      for (const graph of this.graphs) {
        if (graph.name === name && graph.color.toString() === color) {
          graph.hidden = !graph.hidden;
          hidden = graph.hidden;
        }
      }
      legend.classList.toggle('hidden', hidden);
      legend.title = hidden ? 'Click to show plot' : 'Click to hide plot';
      this.draw();
    });
    this.legendContainer.appendChild(legend);
  }

  /** Add the control for displaying the force or energy line-style key. */
  addLineTypeLegend() {
    const legend = document.createElement('span');
    legend.classList.add('info-box');
    legend.title = 'Show a legend for the line types';
    const icon = createIcon('info');
    icon.classList.add('info-icon');
    const label = document.createElement('span');
    label.textContent = 'line types';
    legend.append(icon, label);
    legend.addEventListener('click', () => {
      this.showLineTypeLegend = !this.showLineTypeLegend;
      icon.firstElementChild.setAttribute('href', this.showLineTypeLegend ? '#icon-close' : '#icon-info');
      legend.title = this.showLineTypeLegend ? 'Hide legend for the line types' : 'Show a legend for the line types';
      this.draw();
    });
    this.legendContainer.appendChild(legend);
  }

  /**
   * Should be called when zoom level, shift, or size of the zoomable canvas change
   */
  canvasChange() {
    this.width = this.can.width;
    this.height = this.can.height;
    this.draw();
  }

  /**
   * Draw a plot of the graph
   */
  draw() {
    const can = this.can;
    can.clear();
    const ctx = can.ctx;
    ctx.lineJoin = 'round';
    const xUnit = (typeof GRAPH_PROPERTIES[this.graphType].unit === 'string') ? 's' : GRAPH_PROPERTIES[this.graphType].unit[0];
    const yUnit = (typeof GRAPH_PROPERTIES[this.graphType].unit === 'string')
      ? ( (GRAPH_PROPERTIES[this.graphType].unit === 'm/s') ? 'm/h' : GRAPH_PROPERTIES[this.graphType].unit )
      : ( GRAPH_PROPERTIES[this.graphType].unit[1] );
    if (this.scaleX == 0 || this.scaleY == 0 || can.inDefaultState) {
      if (this.width == 0 || this.height == 0) return;
      this.scaleX = this.width / (this.maxX - this.minX);
      this.scaleY = this.height / (this.maxY - this.minY);
      this.xOrigin = - this.minX * this.scaleX;
      this.yOrigin = - this.minY * this.scaleY;
      const [xL, yL] = can.drawGrid([xUnit, yUnit], 'measure', [this.scaleX, this.scaleY], this.xOrigin, this.yOrigin);
      this.scaleX = (this.width - xL - 2) / (this.maxX - this.minX);
      this.scaleY = (this.height - yL - 2) / (this.maxY - this.minY);
      this.xOrigin = - this.minX * this.scaleX + xL;
      this.yOrigin = - this.minY * this.scaleY + yL;
    }

    can.drawGrid([xUnit, yUnit], true, [this.scaleX, this.scaleY], this.xOrigin, this.yOrigin);

    // draw time marker
    if (typeof GRAPH_PROPERTIES[this.graphType].property === 'string') {
      ctx.strokeStyle = 'black';
      ctx.lineWidth = 2;
      ctx.beginPath();
      ctx.moveTo(...can.p(this.currentTime, this.minY, [this.scaleX, this.scaleY], this.xOrigin, this.yOrigin));
      ctx.lineTo(...can.p(this.currentTime, this.maxY, [this.scaleX, this.scaleY], this.xOrigin, this.yOrigin));
      ctx.stroke();
      ctx.closePath();
    } else { // time marker should be a point on the graph
      for (const graphObj of this.graphs) {
        if (graphObj.hidden) continue;
        ctx.fillStyle = 'black';
        for (let i = 0; i < graphObj.lines.length; i++) {
          for (let j = 1; j < graphObj.coordinates[i].length; j++) {
            const [x, y, t] = graphObj.coordinates[i][j];
            const [x2, y2, t2] = graphObj.coordinates[i][j-1];
            if (this.currentTime >= t2 && this.currentTime <= t) {
              const [px, py] = can.p(x, y, [this.scaleX, this.scaleY], this.xOrigin, this.yOrigin);
              const [px2, py2] = can.p(x2, y2, [this.scaleX, this.scaleY], this.xOrigin, this.yOrigin);
              const frac = (this.currentTime - t2) / (t - t2);
              ctx.beginPath();
              ctx.moveTo(frac * px + (1 - frac) * px2 + 4, frac * py + (1 - frac) * py2);
              ctx.arc(frac * px + (1 - frac) * px2, frac * py + (1 - frac) * py2, 4, 0, 2 * Math.PI);
              ctx.fill();
              ctx.closePath();
              break;
            }
          }
        }
      }
    }

    // draw graphs
    for (const graphObj of this.graphs) {
      if (graphObj.hidden) continue;
      for (let i = 0; i < graphObj.lines.length; i++) {
        let start = true;
        ctx.strokeStyle = (typeof graphObj.color !== 'undefined') ? graphObj.color.toString() : 'black';
        ctx.lineWidth = 2;
        if (graphObj.lines[i] === 'average') ctx.setLineDash([4, 2]);
        else if (graphObj.lines[i] === 'kinetic') ctx.setLineDash([2, 2]);
        else if (graphObj.lines[i] === 'potential') ctx.setLineDash([6, 2]);
        else if (graphObj.lines[i] === 'elastic') ctx.setLineDash([4, 2]);
        else ctx.setLineDash([]);
        // A release-only recording has a measurement but no line segment.
        if (graphObj.coordinates[i].length === 1) {
          const [x, y] = graphObj.coordinates[i][0];
          const [px, py] = can.p(x, y, [this.scaleX, this.scaleY], this.xOrigin, this.yOrigin);
          ctx.fillStyle = ctx.strokeStyle;
          ctx.beginPath();
          ctx.arc(px, py, 2, 0, 2 * Math.PI);
          ctx.fill();
          continue;
        }
        if (typeof GRAPH_PROPERTIES[this.graphType].property === 'string') {
          ctx.beginPath();
          for (const [x, y] of graphObj.coordinates[i]) {
            const [px, py] = can.p(x, y, [this.scaleX, this.scaleY], this.xOrigin, this.yOrigin);
            if (start) {
              ctx.moveTo(px, py);
              start = false;
            } else {
              ctx.lineTo(px, py);
            }
          }
          ctx.stroke();
          ctx.closePath();
        } else {
          for (let j = graphObj.coordinates[i].length-1; j >= 1; j--) {
            const [x, y, t] = graphObj.coordinates[i][j];
            const [x2, y2, t2] = graphObj.coordinates[i][j-1];
            const [px, py] = can.p(x, y, [this.scaleX, this.scaleY], this.xOrigin, this.yOrigin);
            const [px2, py2] = can.p(x2, y2, [this.scaleX, this.scaleY], this.xOrigin, this.yOrigin);
            const tm = (t + t2) / 2;
            ctx.strokeStyle = getRainbowColor((tm - this.minT) / (this.maxT - this.minT));
            ctx.beginPath();
            ctx.moveTo(px, py);
            ctx.lineTo(px2, py2);
            ctx.stroke();
            ctx.closePath();
          }
        }
      }
    }
    ctx.setLineDash([]);

    if (this.showLineTypeLegend && (this.graphType === 'energy' || this.graphType === 'forces')) {
      const [xL, yL] = can.drawGrid([xUnit, yUnit], 'measure', [this.scaleX, this.scaleY], this.xOrigin, this.yOrigin);
      ctx.strokeStyle = 'black';
      ctx.lineWidth = 2;
      ctx.font = `${0.75 * can.pxToCanPx}em ${getComputedStyle(can.canvas).fontFamily}`;
      ctx.textAlign = 'left';
      ctx.textBaseline = 'alphabetic';
      const lineTypes = {
        'energy' : [
          ['total energy', []],
          ['kinetic energy', [2, 2]],
          ['potential energy', [6, 2]],
          ['elastic energy', [4, 2]]
        ],
        'forces' : [
          ['current force', []],
          [`force averaged over ${numToUnitStr(this.forceAvgWindow, 's', 1)}`, [4, 2]]
        ]
      };
      const legendMetrics = [];
      const padding = ctx.measureText('o').width;
      const legendLineWidths = 7 * padding;
      let maxWidth = 0;
      let totalHeight = padding;
      for (const [legend, dash] of lineTypes[this.graphType]) {
        const metrics = ctx.measureText(legend);
        legendMetrics.push(metrics);
        const textW = metrics.width;
        const textH = metrics.actualBoundingBoxAscent + metrics.actualBoundingBoxDescent;
        maxWidth = Math.max(maxWidth, textW + (dash === null ? 0 : legendLineWidths + padding));
        totalHeight += textH + padding;
      }
      ctx.fillStyle = 'rgba(255, 255, 255, 0.85)';
      ctx.fillRect(xL, this.height - yL - totalHeight, maxWidth + 2*padding, totalHeight);
      ctx.fillStyle = 'black';
      let ycoordLow = this.height - yL - padding;
      for (let i = lineTypes[this.graphType].length - 1; i >= 0; i--) {
        const [legend, dash] = lineTypes[this.graphType][i];
        const textH = legendMetrics[i].actualBoundingBoxAscent + legendMetrics[i].actualBoundingBoxDescent;
        if (dash !== null) {
          ctx.setLineDash(dash);
          ctx.beginPath();
          ctx.moveTo(Math.round(xL + padding), Math.round(ycoordLow - textH / 2));
          ctx.lineTo(Math.round(xL + padding + legendLineWidths), Math.round(ycoordLow - textH / 2));
          ctx.stroke();
          ctx.closePath();
          ctx.fillText(legend, xL + 2*padding + legendLineWidths, ycoordLow - legendMetrics[i].actualBoundingBoxDescent);
        } else {
          ctx.fillText(legend, xL + padding, ycoordLow - legendMetrics[i].actualBoundingBoxDescent);
        }
        ycoordLow -= textH + padding;
      }
      ctx.setLineDash([]);
    }

    can.drawGrid([xUnit, yUnit], false, [this.scaleX, this.scaleY], this.xOrigin, this.yOrigin);
  }

  /**
   * Destroy the zoomable canvas (remove canvas from parent)
   */
  destroy() {
    this.can.destroy();
  }
}
