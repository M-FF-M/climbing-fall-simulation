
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

    if (type === 'forces' || type === 'energy') this.addLineTypeLegend();
  }

  /** Append an ordered point to the line for one property of one body. */
  addPoint(index, name, color, property, coordinates) {
    while (index >= this.graphs.length)
      this.graphs.push({hidden: false, lines: [], coordinates: []});
    const graph = this.graphs[index];
    if (graph.name === undefined && name !== undefined) graph.name = name;
    if (graph.color === undefined && color !== undefined) graph.color = color;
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
    this.snapshots.forEach(({time, bodies}, frameIndex) => {
      this.minX = Math.min(this.minX, time);
      this.maxX = Math.max(this.maxX, time);
      const totalEnergy = {};
      if (energyGraph) {
        for (const key of subProperties) totalEnergy[key] = 0;
      }

      bodies.forEach((body, bodyIndex) => {
        const values = body[property];
        if (!values || typeof values !== 'object') return;
        const {color} = body.visibleState;
        let hasPoints = false;
        for (const key of subProperties) {
          const value = values[key];
          if (typeof value === 'number') {
            // Plot the force average at the center of its measurement window.
            const averagedForce = this.graphType === 'forces' && key === 'average' &&
              typeof values.averageWindow === 'number';
            const timeShift = averagedForce ? values.averageWindow / 2 : 0;
            if (averagedForce) this.forceAvgWindow = values.averageWindow;
            this.minY = Math.min(this.minY, value);
            this.maxY = Math.max(this.maxY, value * speedFactor);
            this.addPoint(bodyIndex, body.name, color, key, [time - timeShift, value * speedFactor]);
            if (energyGraph) totalEnergy[key] += value;
          } else if (Array.isArray(value)) {
            const height = value[1];
            this.minY = Math.min(this.minY, height);
            this.maxY = Math.max(this.maxY, height);
            this.addPoint(bodyIndex, body.name, color, key, [time, height]);
          } else {
            continue;
          }
          hasPoints = true;
        }
        // Match the first captured frame's legend, grouping by name and color.
        if (frameIndex === 0 && hasPoints) this.addBodyLegend(body, legendEntries);
      });

      if (energyGraph) {
        for (const key of subProperties) {
          this.addPoint(bodies.length, 'entire system', aggregateColor, key, [time, totalEnergy[key]]);
          this.maxY = Math.max(this.maxY, totalEnergy[key]);
        }
        if (frameIndex === 0) this.addLegend('entire system', aggregateColor.toString());
      }
    });
  }

  /** Build a force–elongation path, retaining time for its color gradient. */
  buildHysteresisSeries({property: [xGroup, yGroup], subProperties: [xKey, yKey]}) {
    const legendEntries = new Map();
    const line = `${xKey}_${yKey}`;
    this.snapshots.forEach(({time, bodies}, frameIndex) => {
      this.minT = Math.min(this.minT, time);
      this.maxT = Math.max(this.maxT, time);
      bodies.forEach((body, index) => {
        const xValue = body[xGroup]?.[xKey];
        const yValue = body[yGroup]?.[yKey];
        const x = Array.isArray(xValue) ? xValue[1] : xValue;
        const y = Array.isArray(yValue) ? yValue[1] : yValue;
        if (typeof x !== 'number' || typeof y !== 'number') return;
        this.minX = Math.min(this.minX, x);
        this.maxX = Math.max(this.maxX, x);
        this.minY = Math.min(this.minY, y);
        this.maxY = Math.max(this.maxY, y);
        this.addPoint(index, body.name, body.visibleState.color, line, [x, y, time]);
        if (frameIndex === 0) this.addBodyLegend(body, legendEntries, true);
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
    const icon = document.createElement('span');
    icon.classList.add('material-symbols-outlined', 'info-icon');
    icon.textContent = 'info';
    const label = document.createElement('span');
    label.textContent = 'line types';
    legend.append(icon, label);
    legend.addEventListener('click', () => {
      this.showLineTypeLegend = !this.showLineTypeLegend;
      icon.textContent = this.showLineTypeLegend ? 'close' : 'info';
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
