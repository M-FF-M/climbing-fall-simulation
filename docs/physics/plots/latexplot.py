
import numpy as np
from copy import copy
import matplotlib.pyplot as plt
from matplotlib import colormaps
from typing import List, Tuple
from math import floor, ceil, log10, sqrt

# Target distances between automatic tick labels in the rendered TikZ picture (cm).
_TICK_DISTANCE = {'x': 1.5, 'y': 0.7}


def _log_ticks(low, high, origin, scale, spacing):
  # Work in exponents so extreme input values never need to be exponentiated.
  minimum = max(1, ceil(spacing / scale))
  unit = 10 ** floor(log10(minimum))
  stride = next(multiplier * unit for multiplier in (1, 2, 5, 10) if multiplier * unit >= minimum)
  first = ceil((low + origin - 1e-12) / stride) * stride
  ticks = [e - origin for e in range(first, floor(high + origin + 1e-12) + 1, stride)]
  if len(ticks) < 2 and high - low < 1:
    # Even a view confined to part of a decade needs readable labels.
    count = 1 + floor((high - low) * scale / spacing)
    return np.linspace(low, high, count) if count > 1 else [(low + high) / 2]
  if not ticks:
    return [(low + high) / 2]
  return ticks


def _log_label(base, exponent):
  if abs(exponent - round(exponent)) < 1e-10:
    return '1' if round(exponent) == 0 else f'{base:g}^{{{round(exponent)}}}'
  return f'{base ** exponent:.5g}'

def print_box(infotext: str) -> None:
    # Length of the text plus spaces on each side
    text_len = len(infotext)
    # Top/bottom border: +---...---+
    border = '+' + '-' * (text_len + 2) + '+'
    # Middle line with text
    middle = '| ' + infotext + ' |'
    print(border)
    print(middle)
    print(border)

def simplify_reumann_witkam(xfloats: List[float], yfloats: List[float], path_tolerance: float) -> None:
  """
  Simplify a 2D path using the Reumann–Witkam algorithm.

  The path is given as two lists xfloats, yfloats of equal length.
  The function modifies these lists in-place to contain the simplified path.
  The first and last point are always preserved.
  """
  n = len(xfloats)
  if n <= 2:
    # Nothing to simplify
    return

  # Helper: perpendicular distance from point (x, y) to the infinite line
  # through (x0, y0) and (x1, y1).
  def perp_dist(x, y, x0, y0, x1, y1):
    dx = x1 - x0
    dy = y1 - y0
    denom = sqrt(dx*dx + dy*dy)
    if denom == 0.0:
      # Degenerate line; distance to a point
      return sqrt((x - x0)**2 + (y - y0)**2)
    # Distance to line (standard formula)
    num = abs(dy * x - dx * y + x1 * y0 - y1 * x0)
    return num / denom

  keep_x = [xfloats[0]]
  keep_y = [yfloats[0]]

  i = 0
  j = 1

  while j < n - 1:
    # Advance j if we have repeated points at the start of the segment
    while j < n - 1 and xfloats[j] == xfloats[i] and yfloats[j] == yfloats[i]:
      j += 1

    if j >= n - 1:
      break

    x0, y0 = xfloats[i], yfloats[i]
    x1, y1 = xfloats[j], yfloats[j]

    # Check for degenerate segment
    dx = x1 - x0
    dy = y1 - y0
    if dx == 0.0 and dy == 0.0:
      # Can't form a valid line; move on
      i = j
      j = i + 1
      continue

    last_inside = j
    k = j + 1

    # Walk forward while points stay within the tolerance strip
    while k < n:
      d = perp_dist(xfloats[k], yfloats[k], x0, y0, x1, y1)
      if d > path_tolerance:
        break
      last_inside = k
      k += 1

    # Ensure progress
    if last_inside <= i:
      last_inside = i + 1

    keep_x.append(xfloats[last_inside])
    keep_y.append(yfloats[last_inside])

    i = last_inside
    j = i + 1

  # Ensure the last point is kept explicitly
  if keep_x[-1] != xfloats[-1] or keep_y[-1] != yfloats[-1]:
    keep_x.append(xfloats[-1])
    keep_y.append(yfloats[-1])

  # Write back into the original lists (in-place modification)
  xfloats[:] = keep_x
  yfloats[:] = keep_y

# class using a part of the matplotlib.pyplot API to offer LaTeX plots
class LatexPlot:
  def __init__(self):
    self._codelength = 0
    self._plt_live = False # False: defer matplotlib calls until show() is called; True: execute matplotlib calls immediately
    self._rainbowcolors = [
      '52, 90, 93',
      '53, 94, 138',
      '83, 163, 150',
      '77, 136, 78',
      '128, 146, 84',
      '255, 212, 58',
      '241, 160, 45',
      '182, 83, 41',
      '151, 95, 96',
      '62, 43, 62'
    ]
    self._rainbowcolornum = len(self._rainbowcolors)
    self._unsupported_fcts = []
    self.reset()
  
  # emulate plt functionality
  def __getattr__(self, name):
    attr = getattr(plt, name)
    if not self._plt_live:
      raise Exception('trying to access unsupported LatexPlot.%s in non-live matplotlib mode (matplotlib calls are deferred until show() is called)' % name)
    self._unsupported_fcts.append(name)
    if len(self._unsupported_fcts) == 1:
      print('WARNING: using unsupported LatexPlot.%s, LaTeX plot result may be off' % name)
      print('         further warnings will only be displayed in batches of 10 unsupported accesses')
    elif (len(self._unsupported_fcts) - 1) % 10 == 0:
      print('WARNING: using unsupported LatexPlot attributes:')
      print('         ' + ', '.join(self._unsupported_fcts[-10:]))
    return attr
  
  # set matplotlib live mode
  # False: defer matplotlib calls until show() is called; True: execute matplotlib calls immediately
  def matplotlib_live_mode(self, val: bool) -> None:
    self._plt_live = val

  # length = 0: only the tikz code, without \begin{tikzpicture}
  # length = 1: tikz code surrounded by \begin{tikzpicture} and \end{tikzpicture}
  # length = 2: standalone LaTeX document
  def tex_code_length(self, length: int) -> None:
    self._codelength = length

  # if you provide a file name here, then the LaTeX code will be written to the specified file
  # (instead of being printed to the console)
  def tex_save_to_file(self, filename: str) -> None:
    self._savetotexfile = filename

  # for use in conjunction with LaTeX beamer presentations:
  # plot lines will be uncovered one after another, in the order in which they were added
  # startidx will be the counter used in the first uncover statement
  def tex_progressive_uncover_from(self, startidx: int) -> None:
    self._uncoveridx = startidx
  
  # ticks (and grid) on the x-axis will appear at the values specified in the list
  def tex_xticks(self, ticks: List[float]) -> None:
    self._xticks = ticks
  
  # ticks (and grid) on the y-axis will appear at the values specified in the list
  def tex_yticks(self, ticks: List[float]) -> None:
    self._yticks = ticks

  # pass a tuple of length 2 with a lower and an upper bound
  # x values in plots outside of this range will not be plotted
  def xlim(self, limits: Tuple[float, float] | float, right: float = None) -> None:
    if not (right is None):
      self._xlimits = (limits, right)
      if self._plt_live:
        plt.xlim((limits, right))
    else:
      self._xlimits = limits
      if self._plt_live:
        plt.xlim(limits)
  
  # pass a tuple of length 2 with a lower and an upper bound
  # y values in plots outside of this range will not be plotted
  def ylim(self, limits: Tuple[float, float] | float, right: float = None) -> None:
    if not (right is None):
      self._ylimits = (limits, right)
      if self._plt_live:
        plt.ylim((limits, right))
    else:
      self._ylimits = limits
      if self._plt_live:
        plt.ylim(limits)
  
  # set the scale for x coordinates
  def tex_xscale(self, scale: float) -> None:
    self._xscale = scale
  
  # set the scale for y coordinates
  def tex_yscale(self, scale: float) -> None:
    self._yscale = scale

  def xscale(self, value, **kwargs):
    """Select linear or logarithmic x coordinates as in matplotlib.pyplot.xscale."""
    self._set_axis_scale('x', value, kwargs)

  def yscale(self, value, **kwargs):
    """Select linear or logarithmic y coordinates as in matplotlib.pyplot.yscale."""
    self._set_axis_scale('y', value, kwargs)

  def _set_axis_scale(self, axis, value, options):
    if value not in ('linear', 'log'):
      raise ValueError("LatexPlot supports the 'linear' and 'log' scales")
    allowed = {'base', 'nonpositive', 'subs'} if value == 'log' else set()
    if options.keys() - allowed:
      raise TypeError(f"unsupported {value} scale options: {options.keys() - allowed}")
    base = options.get('base', 10)
    if not np.isfinite(base) or base <= 1:
      raise ValueError("log base must be finite and greater than one")
    if options.get('nonpositive', 'clip') not in ('mask', 'clip'):
      raise ValueError("nonpositive must be 'mask' or 'clip'")
    subs = options.get('subs')
    if subs is not None and any(not np.isfinite(s) or s <= 0 for s in subs):
      raise ValueError("logarithmic minor tick multiples must be finite and positive")
    self._axis_modes[axis] = (value, options)
    if self._plt_live:
      getattr(plt, axis + 'scale')(value, **options)

  # call with parameter val = True to force both axes to have the same scale
  def tex_equal_axis_scale(self, val: bool) -> None:
    self._equalaxisscale = val

  # pass a tuple of length 2 with a lower and an upper bound
  # x values in plots after scaling to LaTeX coordinates outside of this range will not be plotted
  def tex_xlim(self, limits: Tuple[float, float] | float, right: float = None) -> None:
    if not (right is None):
      self._texxlimits = (limits, right)
    else:
      self._texxlimits = limits
  
  # pass a tuple of length 2 with a lower and an upper bound
  # y values in plots after scaling to LaTeX coordinates outside of this range will not be plotted
  def tex_ylim(self, limits: Tuple[float, float] | float, right: float = None) -> None:
    if not (right is None):
      self._texylimits = (limits, right)
    else:
      self._texylimits = limits

  # set the desired inner width of the plot after scaling to LaTeX coordinates
  def tex_width(self, width: float) -> None:
    self._width = width
  
  # set the desired inner height of the plot after scaling to LaTeX coordinates
  def tex_height(self, height: float) -> None:
    self._height = height

  def tex_axes_at_lower_bounds(self) -> None:
    """Draw the axes along the bottom and left of a cropped panel, in its original units."""
    self._axes_at_lower_bounds = True

  # set the title of the plot
  # tex_title: use a different title only for the LaTeX plot
  def title(self, title: str, tex_title: str = None) -> None:
    self._plttitle = title
    self._tex_plttitle = title if tex_title is None else tex_title
    if self._plt_live:
      plt.title(title)

  # set the label of the x-axis
  # tex_label: use a different label only for the LaTeX plot
  def xlabel(self, label: str, tex_label: str = None) -> None:
    self._pltxlab = label
    self._tex_pltxlab = label if tex_label is None else tex_label
    if self._plt_live:
      plt.xlabel(label)

  # set the label of the y-axis
  # tex_label: use a different label only for the LaTeX plot
  def ylabel(self, label: str, tex_label: str = None) -> None:
    self._pltylab = label
    self._tex_pltylab = label if tex_label is None else tex_label
    if self._plt_live:
      plt.ylabel(label)

  # add a legend to the plot
  # width parameter only affects the LaTeX result: sets the legend width in cm
  def legend(self, loc: str = None, width: float = None) -> None:
    self._addlegend = True
    self._legendlocation = loc
    self._legendwidth = width
    if self._plt_live:
      if not (loc is None):
        plt.legend(loc=loc)
      else:
        plt.legend()

  # add a grid in the background of the coordinate system
  def addgrid(self) -> None:
    self._showgrid = True
    if self._plt_live:
      ax = plt.gca()
      ax.yaxis.grid(color='gray', which='major', linestyle='-')
      ax.yaxis.grid(color='gray', which='minor', linestyle='dashed')
      ax.xaxis.grid(color='gray', which='major', linestyle='-')
      ax.xaxis.grid(color='gray', which='minor', linestyle='dashed')
      plt.minorticks_on()

  # set whether the background grid lines should extend almost as far as the main axis arrows
  # default is false (axis arrows reach further)
  def tex_grid_arrow_extra(self, val: bool) -> None:
    self._bggridarrowextra = val

  # set line width of the axes and the background grid (only for the LaTeX result)
  def tex_axis_grid_linewidth(self, axis: float = None, grid: float = None) -> None:
    self._axislwdith = axis
    self._gridlwidth = grid

  # plot a function, similar to matplotlib's plot function
  # supported functionality:
  # - keyword argument "color" (provide a number between 0 and 1 to select a gradient value)
  # - keyword argument "linewidth"
  # - keyword argument "linestyle" with values "--", "-." and ":"
  # - keyword argument "label"
  # - keyword argument "tex_label": define a label only for the tex code, will not be used by the matplotlib plot
  # - keyword argument "pathtolerance" (only affects the LaTeX result: simplify the plotted paths up to the given tolerance)
  # - keyword argument "labellocation" (only affects the LaTeX result: attach the label directly to the graph,
  #                                     should be set to a number between 0 and 1 to indicate at which fraction of the path the label should be placed)
  # - keyword argument "labelposition" (only affects the LaTeX result: provide a tikz relative placement string to indicate how
  #                                     to place the label relative to labellocation, e.g. "above left" or "above=3mm")
  # - keyword argument "marker": supported values are "o", "^", "s", "p", "H", "8", "*", "D" (adds markers to all points on the line)
  # - keyword argument "markersize" marker size (marker size / 9 = total width in pt in LaTeX), default is 36
  # - keyword argument "tex_markersize": directly supply the marker size for the LaTeX plot (total width in pt)
  # - keyword argument "alpha": opacity
  def plot(self, x: List[float], y: List[float], *arg, **kwarg) -> None:
    pltobj = self._process_new_plot_object({
      'type': 'plot',
      'x' : x,
      'y' : y,
      'arg': arg,
      'kwarg': kwarg
    })
    if self._plt_live:
      plt.plot(pltobj['x'], pltobj['y'], *pltobj['arg'], **pltobj['kwarg'])

  # add a scatter plot, similar to matplotlib's scatter function
  # supported functionality:
  # - argument at index 0 in arg: marker size (marker size / 9 = total width in pt in LaTeX), default is 36
  # - argument at index 1 in arg: color
  # - keyword argument "s" (for marker size)
  # - keyword argument "c" or "color" (provide a number between 0 and 1 to select a gradient value)
  # - keyword argument "label"
  # - keyword argument "tex_label": define a label only for the tex code, will not be used by the matplotlib plot
  # - keyword argument "marker": supported values are "o", "^", "s", "p", "H", "8", "*", "D"
  # - keyword argument "markersize" (see argument at index 0)
  # - keyword argument "tex_markersize": directly supply the marker size for the LaTeX plot (total width in pt)
  # - keyword argument "alpha": opacity
  def scatter(self, x: List[float], y: List[float], *arg, **kwarg) -> None:
    pltobj = self._process_new_plot_object({
      'type': 'scatter',
      'x' : x,
      'y' : y,
      'arg': arg,
      'kwarg': kwarg
    })
    if self._plt_live:
      plt.scatter(pltobj['x'], pltobj['y'], *pltobj['arg'], **pltobj['kwarg'])

  # fill an area between curves, similar to matplotlib's fill_between function
  # supported functionality:
  # - keyword argument "color" (provide a number between 0 and 1 to select a gradient value)
  # - keyword argument "alpha": opacity
  def fill_between(self, x: List[float], y1: float | List[float], y2: float | List[float] = 0, *arg, **kwarg) -> None:
    pltobj = self._process_new_plot_object({
      'type': 'fill_between',
      'x' : x,
      'y' : y1,
      'y2' : y2,
      'arg': arg,
      'kwarg': kwarg
    })
    if self._plt_live:
      plt.fill_between(pltobj['x'], pltobj['y'], pltobj['y2'], *pltobj['arg'], **pltobj['kwarg'])

  # fill a polygon, similar to matplotlib's fill function
  # supported functionality:
  # - keyword argument "color" (provide a number between 0 and 1 to select a gradient value)
  # - keyword argument "alpha": opacity
  def fill(self, x: List[float], y: List[float], *arg, **kwarg) -> None:
    pltobj = self._process_new_plot_object({
      'type': 'fill',
      'x' : x,
      'y' : y,
      'arg': arg,
      'kwarg': kwarg
    })
    if self._plt_live:
      plt.fill(pltobj['x'], pltobj['y'], *pltobj['arg'], **pltobj['kwarg'])

  # append a new plot object to self._plots
  # translates some arguments from matplotlib to LaTeX
  # removes LatexPlot-specific keyword arguments which are not supported by matplotlib
  def _process_new_plot_object(self, plot: dict) -> None:
    colormap = colormaps['viridis']
    default_colors = ['sectionblue', 'tumOrange', 'linkred', 'tumGreen', 'commentpurple']
    tex_to_matplotlib = {
      'sectionblue': 'dodgerblue',
      'tumOrange': 'orange',
      'linkred': 'maroon',
      'tumGreen': 'yellowgreen',
      'commentpurple': 'indigo',
      'mediumblue': 'dodgerblue',
      'darkred': 'maroon',
      'lightgreen': 'yellowgreen',
      'purple': 'indigo'
    }
    matplotlib_to_tex = {
      'r': 'linkred',
      'g': 'tumGreen',
      'b': 'sectionblue',
      'c': 'cyan',
      'm': 'magenta',
      'y': 'yellow',
      'k': 'black',
      'w': 'white',
      # 'orange': 'tumOrange',
      'purple': 'commentpurple',
      'green': 'tumGreen'
    }
    plot_idx = len(self._plots)
    if 'alpha' in plot['kwarg']:
      plot['tex_opacity'] = plot['kwarg']['alpha']
    if 'label' in plot['kwarg'] and 'tex_label' not in plot:
      plot['tex_label'] = plot['kwarg']['label']
    if 'tex_label' in plot['kwarg']:
      plot['tex_label'] = plot['kwarg']['tex_label']
      del plot['kwarg']['tex_label']
    if plot['type'] == 'plot' and 'linestyle' in plot['kwarg']:
      if plot['kwarg']['linestyle'] == '--' or plot['kwarg']['linestyle'] == 'dashed':
        plot['tex_linestyle'] = 'dashed'
      elif plot['kwarg']['linestyle'] == '-.' or plot['kwarg']['linestyle'] == 'dashdotted':
        plot['tex_linestyle'] = 'dashdotted'
      elif plot['kwarg']['linestyle'] == ':' or plot['kwarg']['linestyle'] == 'dotted':
        plot['tex_linestyle'] = 'dotted'
    if plot['type'] == 'plot':
      if 'labellocation' in plot['kwarg'] or 'labelposition' in plot['kwarg']:
        plot['tex_labelloc'] = 0.5
        plot['tex_labelpos'] = None
        if 'labellocation' in plot['kwarg']:
          plot['tex_labelloc'] = plot['kwarg']['labellocation']
          del plot['kwarg']['labellocation']
        if 'labelposition' in plot['kwarg']:
          plot['tex_labelpos'] = plot['kwarg']['labelposition']
          del plot['kwarg']['labelposition']
    if 'markersize' in plot['kwarg']:
      plot['tex_markersize'] = plot['kwarg']['markersize'] / 9
    if plot['type'] == 'scatter':
      ptsize = 4
      if 's' in plot['kwarg']:
        ptsize = plot['kwarg']['s'] / 9
      elif len(plot['arg']) >= 1:
        ptsize = plot['arg'][0] / 9
      plot['tex_markersize'] = ptsize
      plot['tex_marker'] = 'circle'
    if 'marker' in plot['kwarg']:
      plot['tex_marker'] = 'circle'
      if 'tex_markersize' not in plot:
        if 'linewidth' in plot['kwarg']:
          plot['tex_markersize'] = plot['kwarg']['linewidth'] * 3
        else:
          plot['tex_markersize'] = 4
      if plot['kwarg']['marker'] == '^':
        plot['tex_marker'] = 'regular polygon,regular polygon sides=3'
      elif plot['kwarg']['marker'] == 's':
        plot['tex_marker'] = 'regular polygon,regular polygon sides=4'
      elif plot['kwarg']['marker'] == 'p':
        plot['tex_marker'] = 'regular polygon,regular polygon sides=5'
      elif plot['kwarg']['marker'] == 'H':
        plot['tex_marker'] = 'regular polygon,regular polygon sides=6'
      elif plot['kwarg']['marker'] == '8':
        plot['tex_marker'] = 'regular polygon,regular polygon sides=8'
      elif plot['kwarg']['marker'] == '*':
        plot['tex_marker'] = 'star'
      elif plot['kwarg']['marker'] == 'D':
        plot['tex_marker'] = 'diamond'
    if 'tex_markersize' in plot['kwarg']:
      plot['tex_markersize'] = plot['kwarg']['tex_markersize']
      del plot['kwarg']['tex_markersize']
    if 'pathtolerance' in plot['kwarg']:
      plot['tex_pathtolerance'] = plot['kwarg']['pathtolerance']
      del plot['kwarg']['pathtolerance']
    # determine plot color
    if 'tex_color' not in plot:
      color = None
      if 'color' in plot['kwarg']:
        color = plot['kwarg']['color']
        if isinstance(color, (str, np.str_)) and color in tex_to_matplotlib:
          plot['kwarg']['color'] = tex_to_matplotlib[color]
      elif plot['type'] == 'scatter' and 'c' in plot['kwarg']:
        color = plot['kwarg']['c']
        if isinstance(color, (str, np.str_)) and color in tex_to_matplotlib:
          plot['kwarg']['c'] = tex_to_matplotlib[color]
      elif plot['type'] == 'scatter' and len(plot['arg']) >= 2:
        color = plot['arg'][1]
        if isinstance(color, (str, np.str_)) and color in tex_to_matplotlib:
          arglist = list(plot['arg'])
          arglist[1] = tex_to_matplotlib[color]
          plot['arg'] = tuple(arglist)
      if isinstance(color, (int, np.integer, float, np.floating)):
        if plot['type'] == 'scatter':
          if 'c' in plot['kwarg']:
            plot['kwarg']['c'] = colormap(color)
          else:
            arglist = list(plot['arg'])
            arglist[1] = colormap(color)
            plot['arg'] = tuple(arglist)
        else:
          plot['kwarg']['color'] = colormap(color)
        if color <= 0:
          color = 'rainbowa'
        elif color >= 1:
          color = 'rainbow' + chr(self._rainbowcolornum - 1 + ord('a'))
        else:
          clen = self._rainbowcolornum - 1
          coloridx = int(floor(color * clen))
          colorfrac = int(round(100 * (1 - color * clen + floor(color * clen))))
          if coloridx >= clen:
            coloridx = clen - 1
          if coloridx < 0:
            coloridx = 0
          if colorfrac == 100:
            color = 'rainbow' + chr(coloridx + ord('a'))
          elif colorfrac == 0:
            color = 'rainbow' + chr(coloridx+1 + ord('a'))
          else:
            color = 'rainbow' + chr(coloridx + ord('a')) + ('!%d!' % colorfrac) + 'rainbow' + chr(coloridx+1 + ord('a'))
        plot['tex_color'] = color
      elif isinstance(color, (str, np.str_)):
        plot['tex_color'] = color
        if color in matplotlib_to_tex:
          plot['tex_color'] = matplotlib_to_tex[color]
      else:
        plot['tex_color'] = default_colors[plot_idx % len(default_colors)]
    self._plots.append(plot)
    return plot

  # show plot in a matplotlib GUI window
  def show_gui(self) -> None:
    if not self._plt_live:
      for axis, (value, options) in self._axis_modes.items():
        getattr(plt, axis + 'scale')(value, **options)
      for plot in self._plots:
        if plot['type'] == 'plot':
          plt.plot(plot['x'], plot['y'], *plot['arg'], **plot['kwarg'])
        elif plot['type'] == 'scatter':
          plt.scatter(plot['x'], plot['y'], *plot['arg'], **plot['kwarg'])
        elif plot['type'] == 'fill_between':
          plt.fill_between(plot['x'], plot['y'], plot['y2'], *plot['arg'], **plot['kwarg'])
        elif plot['type'] == 'fill':
          plt.fill(plot['x'], plot['y'], *plot['arg'], **plot['kwarg'])
      if not (self._xlimits is None):
        plt.xlim(self._xlimits)
      if not (self._ylimits is None):
        plt.ylim(self._ylimits)
      if not (self._pltxlab is None):
        plt.xlabel(self._pltxlab)
      if not (self._pltylab is None):
        plt.ylabel(self._pltylab)
      if not (self._plttitle is None):
        plt.title(self._plttitle)
      if self._addlegend:
        if not (self._legendlocation is None):
          plt.legend(loc=self._legendlocation)
        else:
          plt.legend()
      if self._showgrid:
        ax = plt.gca()
        ax.yaxis.grid(color='gray', which='major', linestyle='-')
        ax.yaxis.grid(color='gray', which='minor', linestyle='dashed')
        ax.xaxis.grid(color='gray', which='major', linestyle='-')
        ax.xaxis.grid(color='gray', which='minor', linestyle='dashed')
        plt.minorticks_on()
    plt.show()

  def _log_coordinates(self):
    """Prepare a private rendering copy. The GUI always receives the raw data."""
    view = copy(self)
    view._plots = []
    view._log_axes = {}
    for axis, (mode, opts) in self._axis_modes.items():
      if mode != 'log':
        continue
      base = opts.get('base', 10)
      ticks = getattr(self, '_' + axis + 'ticks')
      limits = getattr(self, '_' + axis + 'limits') or (None, None)
      arrays = [np.asarray(p[key]).ravel() for p in self._plots
                for key in ((axis, 'y2') if axis == 'y' and 'y2' in p else (axis,))]
      if ticks is not None:
        arrays.append(np.asarray(ticks))
      positive = [a[(a > 0) & np.isfinite(a)] for a in arrays]
      low = min((a.min() for a in positive if a.size), default=1.)
      high = max((a.max() for a in positive if a.size), default=base)
      low, high = [default if limit is None else limit for limit, default in zip(limits, (low, high))]
      if min(low, high) <= 0 or not np.isfinite([low, high]).all():
        raise ValueError("logarithmic axis limits must be finite and positive")
      low, high = sorted(np.log([low, high]) / np.log(base))
      if low == high:
        low, high = low - .5, high + .5
      view._log_axes[axis] = (base, low)
      setattr(view, '_' + axis + 'limits', (0., high - low))
      if ticks is not None:
        values = np.asarray(ticks, dtype=float)
        if not np.all(np.isfinite(values) & (values > 0)):
          raise ValueError("logarithmic ticks must be finite and positive")
        setattr(view, '_' + axis + 'ticks', np.log(values) / np.log(base) - low)

    for plot in self._plots:
      coordinates = {}
      for key in ('x', 'y', 'y2'):
        if key not in plot:
          continue
        axis = key[0]
        values = np.broadcast_to(np.asarray(plot[key], dtype=float), (len(plot['x']),))
        if axis in view._log_axes:
          base, origin = view._log_axes[axis]
          with np.errstate(divide='ignore', invalid='ignore'):
            transformed = np.log(values) / np.log(base) - origin
          if self._axis_modes[axis][1].get('nonpositive', 'clip') == 'clip':
            transformed = np.where(values <= 0, -1000., transformed)
          values = transformed
        coordinates[key] = values
      valid = np.logical_and.reduce([np.isfinite(a) for a in coordinates.values()])
      # Masked values break paths. Drawing a line between the two sides
      # would imply a value in the missing part of the curve.
      indices = np.flatnonzero(valid)
      segments = np.split(indices, np.flatnonzero(np.diff(indices) != 1) + 1)
      for index, segment in enumerate(segments):
        if not segment.size:
          continue
        part = dict(plot, **{k: a[segment] for k, a in coordinates.items()})
        if index:
          part.pop('tex_label', None)
        view._plots.append(part)
    return view

  def show_tex(self, print_result: bool = True):
    view = self._log_coordinates() if any(v == 'log' for v, _ in self._axis_modes.values()) else copy(self)
    return view._render_tex(print_result)

  def _render_tex(self, print_result):
    latexstr = ''
    xmin = None
    xmax = None
    ymin = None
    ymax = None
    # calculate min & max coordinate values of plots
    for plot in self._plots:
      for x in plot['x']:
        xmin = x if xmin is None else min(xmin, x)
        xmax = x if xmax is None else max(xmax, x)
      if isinstance(plot['y'], (int, np.integer, float, np.floating)):
        ymin = plot['y'] if ymin is None else min(ymin, plot['y'])
        ymax = plot['y'] if ymax is None else max(ymax, plot['y'])
      else:
        for y in plot['y']:
          ymin = y if ymin is None else min(ymin, y)
          ymax = y if ymax is None else max(ymax, y)
      if 'y2' in plot:
        if isinstance(plot['y2'], (int, np.integer, float, np.floating)):
          ymin = plot['y2'] if ymin is None else min(ymin, plot['y2'])
          ymax = plot['y2'] if ymax is None else max(ymax, plot['y2'])
        else:
          for y in plot['y2']:
            ymin = y if ymin is None else min(ymin, y)
            ymax = y if ymax is None else max(ymax, y)
    # incorporate tickmarks in min & max coordinate values
    if not (self._xticks is None):
      for x in self._xticks:
        xmin = x if xmin is None else min(xmin, x)
        xmax = x if xmax is None else max(xmax, x)
    if not (self._yticks is None):
      for y in self._yticks:
        ymin = y if ymin is None else min(ymin, y)
        ymax = y if ymax is None else max(ymax, y)
    # set min or max bound to 0 if it is close to 0
    if xmin is None:
      xmin, xmax = 0., 1.
    if ymin is None:
      ymin, ymax = 0., 1.
    if xmin > 0 and (xmax - xmin) / xmin >= 5:
      xmin = 0
    if xmax < 0 and (xmax - xmin) / (-xmax) >= 5:
      xmax = 0
    if ymin > 0 and (ymax - ymin) / ymin >= 5:
      ymin = 0
    if ymax < 0 and (ymax - ymin) / (-ymax) >= 5:
      ymax = 0
    # take user preferences into account
    if not (self._xlimits is None):
      if not (self._xlimits[0] is None):
        xmin = self._xlimits[0]
      if not (self._xlimits[1] is None):
        xmax = self._xlimits[1]
    if not (self._ylimits is None):
      if not (self._ylimits[0] is None):
        ymin = self._ylimits[0]
      if not (self._ylimits[1] is None):
        ymax = self._ylimits[1]
    # ensure xmax > xmin and ymax > ymin
    if xmin > xmax:
      xmin, xmax = xmax, xmin
    if ymin > ymax:
      ymin, ymax = ymax, ymin
    if xmin == xmax:
      xmin -= 0.5
      xmax += 0.5
    if ymin == ymax:
      ymin -= 0.5
      ymax += 0.5
    # calculate plot scale
    if (self._xscale is None) and (self._width is None) and (self._texxlimits is None):
      self._width = 10
    if (self._yscale is None) and (self._height is None) and (self._texylimits is None):
      self._height = 5
    if (self._xscale is None) and (self._width is None) and not (self._texxlimits is None):
      if not (self._texxlimits[0] is None) and not (self._texxlimits[1] is None):
        self._width = self._texxlimits[1] - self._texxlimits[0]
      else:
        self._width = 10
    if (self._yscale is None) and (self._height is None) and not (self._texylimits is None):
      if not (self._texylimits[0] is None) and not (self._texylimits[1] is None):
        self._height = self._texylimits[1] - self._texylimits[0]
      else:
        self._height = 5
    if (self._xscale is None) and not (self._width is None):
      self._xscale = self._width / (xmax - xmin)
    if (self._yscale is None) and not (self._height is None):
      self._yscale = self._height / (ymax - ymin)
    if self._equalaxisscale:
      scale = min(self._xscale, self._yscale)
      self._xscale = scale
      self._yscale = scale
    # incorporate LaTeX min and max coordinate values into xmin, xmax, ymin, ymax
    if not (self._texxlimits is None):
      if not (self._texxlimits[0] is None):
        xmin = max(xmin, self._texxlimits[0] / self._xscale)
      if not (self._texxlimits[1] is None):
        xmax = min(xmax, self._texxlimits[1] / self._xscale)
    if not (self._texylimits is None):
      if not (self._texylimits[0] is None):
        ymin = max(ymin, self._texylimits[0] / self._yscale)
      if not (self._texylimits[1] is None):
        ymax = min(ymax, self._texylimits[1] / self._yscale)
    # ensure xmax > xmin and ymax > ymin
    if xmin > xmax:
      xmin, xmax = xmax, xmin
    if ymin > ymax:
      ymin, ymax = ymax, ymin
    if xmin == xmax:
      xmin -= 0.5 / self._xscale
      xmax += 0.5 / self._xscale
    if ymin == ymax:
      ymin -= 0.5 / self._yscale
      ymax += 0.5 / self._yscale
    
    maxlinewidth = 0
    maxmarkerwidth = 0
    for plot_idx, plot in enumerate(self._plots):
      if plot['type'] == 'plot' and 'linewidth' in plot['kwarg']:
        maxlinewidth = max(maxlinewidth, plot['kwarg']['linewidth'] * 0.035146)
      if 'tex_markersize' in plot:
        maxmarkerwidth = max(maxmarkerwidth, plot['tex_markersize'] * 0.035146)
    maxobjwidth = max(maxlinewidth, maxmarkerwidth)
    extramaxwidth = (maxobjwidth - maxlinewidth) / 2

    # plot settings
    snake_dist = 0.45 # distance of squiggly line to grid lines for showing that axis is further away from plot
    grad_snake_dist = 0.25 # distance of gradient to squiggly lines (should be smaller than snake_dist)
    grid_extra = 0.1 # extra grid shown if axis is futher away from plot
    tick_size = 0.1 # half of the tickmark length
    arrow_extra = 0.4 # extra axis length for arrow tip
    gradient_size = 0.4 # size of gradient to mark out-of-bounds values

    out_of_range_below = False # whether some of the y-values are out of range above the plot
    out_of_range_above = False # whether some of the y-values are out of range below the plot
    squiggle_below = False
    squiggle_above = False
    squiggle_left = False
    squiggle_right = False
    x_axis_texy = 0 if self._axes_at_lower_bounds else (-ymin) * self._yscale
    y_axis_texx = 0 if self._axes_at_lower_bounds else (-xmin) * self._xscale
    # xmin, xmax, ymin, ymax in LaTeX coordinates
    maxlinewidth *= 1.2
    xmin_sc = min(0, y_axis_texx) - maxlinewidth
    xmax_sc = max((xmax - xmin) * self._xscale, y_axis_texx) + maxlinewidth
    ymin_sc = min(0, x_axis_texy) - maxlinewidth
    ymax_sc = max((ymax - ymin) * self._yscale, x_axis_texy) + maxlinewidth
    xstart = min(0, y_axis_texx)
    xend = max((xmax - xmin) * self._xscale, y_axis_texx)
    ystart = min(0, x_axis_texy)
    yend = max((ymax - ymin) * self._yscale, x_axis_texy)
    if x_axis_texy < - 2 * (grid_extra + snake_dist):
      x_axis_texy = - 2 * (grid_extra + snake_dist)
      squiggle_below = True
      ymin_sc = - (grid_extra + snake_dist) - maxlinewidth
      ystart = - 2 * (grid_extra + snake_dist)
    if x_axis_texy > (ymax - ymin) * self._yscale + 2 * (grid_extra + snake_dist):
      x_axis_texy = (ymax - ymin) * self._yscale + 2 * (grid_extra + snake_dist)
      squiggle_above = True
      ymax_sc = (ymax - ymin) * self._yscale + (grid_extra + snake_dist) + maxlinewidth
      yend = (ymax - ymin) * self._yscale + 2 * (grid_extra + snake_dist)
    if y_axis_texx < - 2 * (grid_extra + snake_dist):
      y_axis_texx = - 2 * (grid_extra + snake_dist)
      squiggle_left = True
      xmin_sc = - (grid_extra + snake_dist) - maxlinewidth
      xstart = - 2 * (grid_extra + snake_dist)
    if y_axis_texx > (xmax - xmin) * self._xscale + 2 * (grid_extra + snake_dist):
      y_axis_texx = (xmax - xmin) * self._xscale + 2 * (grid_extra + snake_dist)
      squiggle_right = True
      xmax_sc = (xmax - xmin) * self._xscale + (grid_extra + snake_dist) + maxlinewidth
      xend = (xmax - xmin) * self._xscale + 2 * (grid_extra + snake_dist)
    for plot in self._plots:
      if plot['type'] == 'scatter':
        continue
      for idx in range(len(plot['x'])):
        x = plot['x'][idx]
        y = plot['y'] if isinstance(plot['y'], (int, np.integer, float, np.floating)) else plot['y'][idx]
        y2 = (plot['y2'] if isinstance(plot['y2'], (int, np.integer, float, np.floating)) else plot['y2'][idx]) if 'y2' in plot else 0
        x_sc = (x - xmin) * self._xscale
        y_sc = (y - ymin) * self._yscale
        y2_sc = (y2 - ymin) * self._yscale
        if x_sc >= xmin_sc and x_sc <= xmax_sc:
          if y_sc < ymin_sc:
            out_of_range_below = True
          if y_sc > ymax_sc:
            out_of_range_above = True
          if y2_sc < ymin_sc:
            out_of_range_below = True
          if y2_sc > ymax_sc:
            out_of_range_above = True
    if out_of_range_below and ymin < 0:
      ymin_sc -= gradient_size + maxlinewidth * 0.56
      ystart -= gradient_size + maxlinewidth * 0.56
    else:
      out_of_range_below = False
    if out_of_range_above and ymax > 0:
      ymax_sc += gradient_size + maxlinewidth * 0.56
      yend += gradient_size + maxlinewidth * 0.56
    else:
      out_of_range_above = False
    for plot in self._plots:
      # calculate scaled coordinates
      plot['x_sc'] = []
      plot['y_sc'] = []
      plot['y2_sc'] = []
      plot['x_sc_out_of_range'] = []
      plot['y_sc_out_of_range'] = []
      plot['y2_sc_out_of_range'] = []
      plot['coord_out_of_marker_range'] = []
      if 'tex_labelloc' in plot:
        cidx = round(max(0, min(1, plot['tex_labelloc'])) * (len(plot['x']) - 1))
        x = plot['x'][cidx]
        y = plot['y'] if isinstance(plot['y'], (int, np.integer, float, np.floating)) else plot['y'][cidx]
        x_sc = (x - xmin) * self._xscale
        y_sc = (y - ymin) * self._yscale
        plot['x_labelloc'] = x_sc
        plot['y_labelloc'] = y_sc
      for idx in range(len(plot['x'])):
        x = plot['x'][idx]
        y = plot['y'] if isinstance(plot['y'], (int, np.integer, float, np.floating)) else plot['y'][idx]
        y2 = (plot['y2'] if isinstance(plot['y2'], (int, np.integer, float, np.floating)) else plot['y2'][idx]) if 'y2' in plot else 0
        x_sc = (x - xmin) * self._xscale
        y_sc = (y - ymin) * self._yscale
        y2_sc = (y2 - ymin) * self._yscale
        x_out_of_range = 0
        if x_sc < xmin_sc:
          x_out_of_range = -1
        if x_sc > xmax_sc:
          x_out_of_range = 1
        if x_out_of_range != 0 and plot['type'] == 'scatter':
          continue
        y_out_of_range = 0
        if y_sc < ymin_sc:
          y_out_of_range = -1
        if y_sc > ymax_sc:
          y_out_of_range = 1
        if y_out_of_range != 0 and plot['type'] == 'scatter':
          continue
        if x_sc < xmin_sc + maxlinewidth * 0.917 or x_sc > xmax_sc - maxlinewidth * 0.917 or y_sc < ymin_sc + maxlinewidth * 0.917 or y_sc > ymax_sc - maxlinewidth * 0.917:
          if plot['type'] == 'scatter':
            continue
          plot['coord_out_of_marker_range'].append(True)
        else:
          plot['coord_out_of_marker_range'].append(False)
        y2_out_of_range = 0
        if y2_sc < ymin_sc:
          y2_out_of_range = -1
        if y2_sc > ymax_sc:
          y2_out_of_range = 1
        plot['x_sc'].append(x_sc)
        plot['y_sc'].append(y_sc)
        plot['y2_sc'].append(y2_sc)
        plot['x_sc_out_of_range'].append(x_out_of_range)
        plot['y_sc_out_of_range'].append(y_out_of_range)
        plot['y2_sc_out_of_range'].append(y2_out_of_range)
      if plot['type'] == 'fill_between':
        plot['x_sc'].extend(reversed(plot['x_sc']))
        plot['x_sc'].append(plot['x_sc'][0])
        plot['y_sc'].extend(reversed(plot['y2_sc']))
        plot['y_sc'].append(plot['y_sc'][0])
        plot['x_sc_out_of_range'].extend(reversed(plot['x_sc_out_of_range']))
        plot['x_sc_out_of_range'].append(plot['x_sc_out_of_range'][0])
        plot['y_sc_out_of_range'].extend(reversed(plot['y2_sc_out_of_range']))
        plot['y_sc_out_of_range'].append(plot['y_sc_out_of_range'][0])
        plot['coord_out_of_marker_range'].extend(reversed(plot['coord_out_of_marker_range']))
        plot['coord_out_of_marker_range'].append(plot['coord_out_of_marker_range'][0])
      if plot['type'] == 'fill':
        plot['x_sc'].append(plot['x_sc'][0])
        plot['y_sc'].append(plot['y_sc'][0])
        plot['x_sc_out_of_range'].append(plot['x_sc_out_of_range'][0])
        plot['y_sc_out_of_range'].append(plot['y_sc_out_of_range'][0])
        plot['coord_out_of_marker_range'].append(plot['coord_out_of_marker_range'][0])
    
    # determine tick marks
    def autoticks(desired_space, scale, l, u):
      des_space_orig = desired_space / scale
      des_space_orig_pow = log10(des_space_orig)
      des_space_orig_pow_fl = floor(des_space_orig_pow)
      des_space_orig_pow_rem = des_space_orig_pow - des_space_orig_pow_fl
      line_space_orig = 1
      if des_space_orig_pow_rem <= log10(1.1):
        line_space_orig = 10 ** des_space_orig_pow_fl
      elif des_space_orig_pow_rem <= log10(2.1):
        line_space_orig = 2 * 10 ** des_space_orig_pow_fl
      elif des_space_orig_pow_rem <= log10(2.6):
        line_space_orig = 2.5 * 10 ** des_space_orig_pow_fl
      elif des_space_orig_pow_rem <= log10(5.1):
        line_space_orig = 5 * 10 ** des_space_orig_pow_fl
      else:
        line_space_orig = 10 ** (des_space_orig_pow_fl + 1)
      lowest_line = ceil(l / line_space_orig - 0.01)
      highest_line = floor(u / line_space_orig + 0.01)
      ticks = []
      for line_idx in range(lowest_line, highest_line+1):
        if line_idx == 0:
          continue
        ticks.append(line_idx * line_space_orig)
      return ticks
    if self._xticks is None:
      self._xticks = (_log_ticks(xmin, xmax, self._log_axes['x'][1], self._xscale, _TICK_DISTANCE['x'])
                      if 'x' in self._log_axes else autoticks(_TICK_DISTANCE['x'], self._xscale, xmin, xmax))
    if self._yticks is None:
      self._yticks = (_log_ticks(ymin, ymax, self._log_axes['y'][1], self._yscale, _TICK_DISTANCE['y'])
                      if 'y' in self._log_axes else autoticks(_TICK_DISTANCE['y'], self._yscale, ymin, ymax))

    # draw background grid
    gridp = ''
    if not (self._gridlwidth is None):
      gridp = ',line width=%.5gpt' % self._gridlwidth
    xpower = None
    for x in self._xticks:
      if x != 0:
        xpower = (floor(log10(abs(x))) if xpower is None else min(xpower, floor(log10(abs(x)))))
      xtex = (x - xmin) * self._xscale
      if self._showgrid:
        latexstr += '\\draw[gray,dashed%s] (%.2f, %.2f) -- (%.2f, %.2f);\n' % (gridp, xtex, ystart, xtex, yend + (arrow_extra - tick_size if self._bggridarrowextra and not out_of_range_above else 0))
    if 'x' in self._log_axes or xpower is None or (xpower >= -3 and xpower <= 3):
      xpower = 0
    xbase = 10 ** xpower
    ypower = None
    for y in self._yticks:
      if y != 0:
        ypower = (floor(log10(abs(y))) if ypower is None else min(ypower, floor(log10(abs(y)))))
      ytex = (y - ymin) * self._yscale
      if self._showgrid:
        latexstr += '\\draw[gray,dashed%s] (%.2f, %.2f) -- (%.2f, %.2f);\n' % (gridp, xstart, ytex, xend + (arrow_extra - tick_size if self._bggridarrowextra else 0), ytex)
    if 'y' in self._log_axes or ypower is None or (ypower >= -3 and ypower <= 3):
      ypower = 0
    ybase = 10 ** ypower

    # draw plots
    def map_to_range(x1, y1, x2, y2):
      goal_x1 = x1
      if x1 < xmin_sc:
        goal_x1 = xmin_sc
      if x1 > xmax_sc:
        goal_x1 = xmax_sc
      if goal_x1 != x1:
        if x1 == x2:
          y1 = y2
        else:
          y1 = y1 + (y2 - y1) / (x2 - x1) * (goal_x1 - x1)
        x1 = goal_x1
      goal_y1 = y1
      if y1 < ymin_sc:
        if y2 < ymin_sc:
          return x1, ymin_sc
        goal_y1 = ymin_sc
      if y1 > ymax_sc:
        if y2 > ymax_sc:
          return x1, ymax_sc
        goal_y1 = ymax_sc
      if goal_y1 != y1:
        if y1 == y2:
          x1 = x2
        else:
          x1 = x1 + (goal_y1 - y1) * (x2 - x1) / (y2 - y1)
        y1 = goal_y1
      return x1, y1
    for plot_idx, plot in enumerate(self._plots):
      drawop = ''
      fillop = ''
      if 'tex_opacity' in plot:
        drawop = ',opacity=%.5g' % plot['tex_opacity']
        fillop = ',fill opacity=%.5g' % plot['tex_opacity']
      if plot['type'] == 'plot' or plot['type'] == 'fill_between' or plot['type'] == 'fill':
        marker_plot = ''
        path_tolerance = 0.007
        if 'tex_pathtolerance' in plot:
          path_tolerance = plot['tex_pathtolerance']
        line_str = ''
        if not (self._uncoveridx is None):
          line_str += '\\uncover<%d>{' % (self._uncoveridx + plot_idx)
        if plot['type'] == 'plot':
          param_str = plot['tex_color']
          if 'linewidth' in plot['kwarg']:
            param_str += ',line width=%.5gpt' % plot['kwarg']['linewidth']
          if 'tex_linestyle' in plot:
            param_str += ',' + plot['tex_linestyle']
          param_str += drawop
          line_str += '\\draw[%s] ' % param_str
        elif plot['type'] == 'fill_between' or plot['type'] == 'fill':
          param_str = plot['tex_color'] + fillop
          line_str += '\\fill[%s] ' % param_str
        def append_pt(xt, yt, xfloats, yfloats, last_xt, last_yt):
          if last_xt is None or last_yt is None or abs(xt - last_xt) >= 0.02 or abs(yt - last_yt) >= 0.02 or (abs(xt - last_xt) > 0 and abs(yt - last_yt) / abs(xt - last_xt) > 5) or (abs(xt - last_xt) == 0 and abs(yt - last_yt) > 0) or (abs(yt - last_yt) > 0 and abs(xt - last_xt) / abs(yt - last_yt) > 5) or (abs(yt - last_yt) == 0 and abs(xt - last_xt) > 0):
            xfloats.append(xt)
            yfloats.append(yt)
            return xt, yt
          return last_xt, last_yt
        xfloats = []
        yfloats = []
        last_xt = None
        last_yt = None
        for ptidx in range(len(plot['x_sc'])):
          xt = plot['x_sc'][ptidx]
          yt = plot['y_sc'][ptidx]
          if plot['x_sc_out_of_range'][ptidx] != 0:
            if ptidx-1 >= 0 and plot['x_sc_out_of_range'][ptidx-1] != plot['x_sc_out_of_range'][ptidx]:
              x2 = plot['x_sc'][ptidx-1]
              y2 = plot['y_sc'][ptidx-1]
              xtn, ytn = map_to_range(xt, yt, x2, y2)
              last_xt, last_yt = append_pt(xtn, ytn, xfloats, yfloats, last_xt, last_yt)
            if ptidx+1 < len(plot['x_sc']) and plot['x_sc_out_of_range'][ptidx+1] != plot['x_sc_out_of_range'][ptidx]:
              x2 = plot['x_sc'][ptidx+1]
              y2 = plot['y_sc'][ptidx+1]
              xtn, ytn = map_to_range(xt, yt, x2, y2)
              last_xt, last_yt = append_pt(xtn, ytn, xfloats, yfloats, last_xt, last_yt)
          if plot['y_sc_out_of_range'][ptidx] != 0:
            if ptidx-1 >= 0 and plot['y_sc_out_of_range'][ptidx-1] != plot['y_sc_out_of_range'][ptidx]:
              x2 = plot['x_sc'][ptidx-1]
              y2 = plot['y_sc'][ptidx-1]
              xtn, ytn = map_to_range(xt, yt, x2, y2)
              last_xt, last_yt = append_pt(xtn, ytn, xfloats, yfloats, last_xt, last_yt)
            if ptidx+1 < len(plot['x_sc']) and plot['y_sc_out_of_range'][ptidx+1] != plot['y_sc_out_of_range'][ptidx]:
              x2 = plot['x_sc'][ptidx+1]
              y2 = plot['y_sc'][ptidx+1]
              xtn, ytn = map_to_range(xt, yt, x2, y2)
              last_xt, last_yt = append_pt(xtn, ytn, xfloats, yfloats, last_xt, last_yt)
          if plot['x_sc_out_of_range'][ptidx] == 0 and plot['y_sc_out_of_range'][ptidx] == 0:
            last_xt, last_yt = append_pt(xt, yt, xfloats, yfloats, last_xt, last_yt)
            if plot['type'] == 'plot' and 'tex_marker' in plot and not plot['coord_out_of_marker_range'][ptidx]:
              marker_plot += '\\node[%s,fill=%s%s,minimum width=%.5gpt%s,inner sep=0pt] at (%.3f, %.3f) {};\n' % (plot['tex_marker'], plot['tex_color'], fillop, plot['tex_markersize'], (',minimum height=%.5gpt' % plot['tex_markersize'] if plot['tex_marker'] == 'diamond' else ''), xt, yt)
        if len(xfloats) > 2 and not (path_tolerance is None) and path_tolerance > 0:
          simplify_reumann_witkam(xfloats, yfloats, path_tolerance)
        norm0 = lambda s : '0' if s == '-0' else s
        xvals = [norm0(('%.3f' % v).rstrip('0').rstrip('.')) for v in xfloats]
        yvals = [norm0(('%.3f' % v).rstrip('0').rstrip('.')) for v in yfloats]
        coord_strs = []
        vidx = 0
        while vidx < len(xvals):
          coord_strs.append('(%s, %s)' % (xvals[vidx], yvals[vidx]))
          cidx = vidx
          while cidx+1 < len(xvals) and yvals[cidx+1] == yvals[vidx]:
            cidx += 1
          vidx = max(vidx+1, cidx)
        line_str += ' -- '.join(coord_strs)
        line_str += ';'
        if not (self._uncoveridx is None):
          line_str += '}'
        line_str += '\n'
        if len(coord_strs) >= 2:
          latexstr += '\\begin{scope}\n'
          latexstr += '  \\clip (%.2f, %.2f) rectangle (%.2f, %.2f);\n' % (xmin_sc + maxlinewidth * 0.56, ymin_sc + maxlinewidth * 0.56, xmax_sc - maxlinewidth * 0.56, ymax_sc - maxlinewidth * 0.56)
          latexstr += '  ' + line_str
          latexstr += '\\end{scope}\n'
        if marker_plot != '':
          latexstr += marker_plot
      if plot['type'] == 'scatter':
        if not (self._uncoveridx is None):
          latexstr += '\\uncover<%d>{\n' % (self._uncoveridx + plot_idx)
        for ptidx in range(len(plot['x_sc'])):
          xt = plot['x_sc'][ptidx]
          yt = plot['y_sc'][ptidx]
          if not (self._uncoveridx is None):
            latexstr += '  '
          latexstr += '\\node[%s,fill=%s%s,minimum width=%.5gpt%s,inner sep=0pt] at (%.3f, %.3f) {};\n' % (plot['tex_marker'], plot['tex_color'], fillop, plot['tex_markersize'], (',minimum height=%.5gpt' % plot['tex_markersize'] if plot['tex_marker'] == 'diamond' else ''), xt, yt)
        if not (self._uncoveridx is None):
          latexstr += '}\n'
    
    scopereplacestr = '\\end{scope}\n'
    scopereplacestr += '\\begin{scope}\n'
    scopereplacestr += '  \\clip (%.2f, %.2f) rectangle (%.2f, %.2f);\n' % (xmin_sc + maxlinewidth * 0.56, ymin_sc + maxlinewidth * 0.56, xmax_sc - maxlinewidth * 0.56, ymax_sc - maxlinewidth * 0.56)
    latexstr = latexstr.replace(scopereplacestr, '')
    
    # draw gradients for out-of-range values
    if out_of_range_below:
      latexstr += '\\fill[white, path fading=north] (%.2f,%.2f) rectangle (%.2f,%.2f);\n' % (xmin_sc, ymin_sc + maxlinewidth * 0.56, xmax_sc, ymin_sc + gradient_size + maxlinewidth * 0.56)
      latexstr += '\\fill[white] (%.2f,%.2f) rectangle (%.2f,%.2f);\n' % (xmin_sc, ymin_sc - extramaxwidth, xmax_sc, ymin_sc + maxlinewidth * 0.56 + 0.01)
    if out_of_range_above:
      latexstr += '\\fill[white, path fading=south] (%.2f,%.2f) rectangle (%.2f,%.2f);\n' % (xmin_sc, ymax_sc - maxlinewidth * 0.56, xmax_sc, ymax_sc - gradient_size - maxlinewidth * 0.56)
      latexstr += '\\fill[white] (%.2f,%.2f) rectangle (%.2f,%.2f);\n' % (xmin_sc, ymax_sc + extramaxwidth, xmax_sc, ymax_sc - maxlinewidth * 0.56 - 0.01)

    # draw axes
    axisp = ''
    tickp = ''
    if not (self._axislwdith is None):
      axisp = ',line width=%.5gpt' % self._axislwdith
      tickp = '[%s]' % axisp.lstrip(',')
    title_at = {'right': '(%.2f, %.2f)' % (xend + arrow_extra, x_axis_texy),
                'above': '(%.2f, %.2f)' % (y_axis_texx, yend + arrow_extra)}
    latexstr += '\\draw[->%s] (%.2f, %.2f) -- %s;\n' % (axisp, xstart - arrow_extra/2, x_axis_texy, title_at['right'])
    latexstr += '\\draw[->%s] (%.2f, %.2f) -- %s;\n' % (axisp, y_axis_texx, ystart - arrow_extra/2, title_at['above'])

    def tick_label(value, side, offset_from_crossing, at_axis_end):
      # Coordinates in the exported drawing are rounded to 0.01 cm.
      if not at_axis_end or abs(offset_from_crossing) >= .005:
        return 'node[%s] {$%s$}' % (side, value)
      # The perpendicular axis projects past this tick. Leave half a tick
      # less clearance than at a regular label, on either end of the axis.
      extension = arrow_extra if side in ('above', 'right') else arrow_extra / 2
      shift = extension - 1.5 * tick_size
      name = ''
      if side in title_at:
        name = f' (tick-at-{side}-tip)'
        edge = 'north' if side == 'above' else 'east'
        title_at[side] = f'(tick-at-{side}-tip.{edge})'
      return 'node[%s=%.2fcm]%s {$%s$}' % (side, shift, name, value)

    # draw tickmarks
    for axis, (base, origin) in self._log_axes.items():
      subs = self._axis_modes[axis][1].get('subs')
      if subs is None:
        continue
      low, high, scale = (xmin, xmax, self._xscale) if axis == 'x' else (ymin, ymax, self._yscale)
      for multiple in subs:
        offset = np.log(multiple) / np.log(base) - origin
        for exponent in range(ceil(low - offset), floor(high - offset) + 1):
          pos = (exponent + offset - low) * scale
          if axis == 'x':
            ends = (pos, x_axis_texy - tick_size / 2, pos, x_axis_texy + tick_size / 2)
          else:
            ends = (y_axis_texx - tick_size / 2, pos, y_axis_texx + tick_size / 2, pos)
          latexstr += '\\draw%s (%.2f, %.2f) -- (%.2f, %.2f);\n' % ((tickp,) + ends)
    above = ymax <= 0 and not self._axes_at_lower_bounds
    right = xmax <= 0 and not self._axes_at_lower_bounds
    for x in self._xticks:
      xlabnum = (_log_label(self._log_axes['x'][0], x + self._log_axes['x'][1])
                 if 'x' in self._log_axes else '%.5g' % (x / xbase))
      xtex = (x - xmin) * self._xscale
      delta = tick_size if above else -tick_size
      node = tick_label(xlabnum, 'above' if above else 'below', xtex - y_axis_texx, above or ymin >= 0 or self._axes_at_lower_bounds)
      latexstr += '\\draw%s (%.2f, %.2f) -- (%.2f, %.2f) %s;\n' % (tickp, xtex, x_axis_texy-delta, xtex, x_axis_texy+delta, node)
    for y in self._yticks:
      ylabnum = (_log_label(self._log_axes['y'][0], y + self._log_axes['y'][1])
                 if 'y' in self._log_axes else '%.5g' % (y / ybase))
      ytex = (y - ymin) * self._yscale
      delta = tick_size if right else -tick_size
      node = tick_label(ylabnum, 'right' if right else 'left', ytex - x_axis_texy, right or xmin >= 0 or self._axes_at_lower_bounds)
      latexstr += '\\draw%s (%.2f, %.2f) -- (%.2f, %.2f) %s;\n' % (tickp, y_axis_texx-delta, ytex, y_axis_texx+delta, ytex, node)
    for side, title in (('right', self._tex_pltxlab), ('above', self._tex_pltylab)):
      if title is not None:
        latexstr += '\\node[%s] at %s {%s};\n' % (side, title_at[side], title)
    if xpower != 0:
      latexstr += '\\node[%s=3mm] at (%.2f, %.2f) {$\\cdot 10^{%d}$};\n' % (('above' if above else 'below'), xend + arrow_extra, x_axis_texy, xpower)
    if ypower != 0:
      latexstr += '\\node[%s=5mm] at (%.2f, %.2f) {$\\cdot 10^{%d}$};\n' % (('right' if right else 'left'), y_axis_texx, yend + arrow_extra, ypower)
    # draw squiggly lines indicating that axes are further away from plot
    xtex_sq = 0
    ytex_sq = 0
    if squiggle_below:
      ytex_sq = x_axis_texy + (grid_extra + snake_dist)
    if squiggle_above:
      ytex_sq = x_axis_texy - (grid_extra + snake_dist)
    if squiggle_left:
      xtex_sq = y_axis_texx + (grid_extra + snake_dist)
    if squiggle_right:
      xtex_sq = y_axis_texx - (grid_extra + snake_dist)
    if squiggle_below or squiggle_above:
      latexstr += '\\fill[white, path fading=north] (%.2f,%.2f) rectangle (%.2f,%.2f);\n' % (xstart - (2 if xmin >= 0 else 1) * arrow_extra, ytex_sq + snake_dist, xend + (2 if xmax <= 0 else 1) * arrow_extra, ytex_sq + grad_snake_dist)
      latexstr += '\\fill[white, path fading=south] (%.2f,%.2f) rectangle (%.2f,%.2f);\n' % (xstart - (2 if xmin >= 0 else 1) * arrow_extra, ytex_sq - snake_dist, xend + (2 if xmax <= 0 else 1) * arrow_extra, ytex_sq - grad_snake_dist)
      latexstr += '\\fill[white] (%.2f,%.2f) rectangle (%.2f,%.2f);\n' % (xstart - (2 if xmin >= 0 else 1) * arrow_extra, ytex_sq + grad_snake_dist + 0.01, xend + (2 if xmax <= 0 else 1) * arrow_extra, ytex_sq - grad_snake_dist - 0.01)
    if squiggle_left or squiggle_right:
      latexstr += '\\fill[white, path fading=east] (%.2f,%.2f) rectangle (%.2f,%.2f);\n' % (xtex_sq + snake_dist, ystart - (2 if ymin >= 0 else 1) * arrow_extra, xtex_sq + grad_snake_dist, yend + (2 if ymax <= 0 else 1) * arrow_extra)
      latexstr += '\\fill[white, path fading=west] (%.2f,%.2f) rectangle (%.2f,%.2f);\n' % (xtex_sq - snake_dist, ystart - (2 if ymin >= 0 else 1) * arrow_extra, xtex_sq - grad_snake_dist, yend + (2 if ymax <= 0 else 1) * arrow_extra)
      latexstr += '\\fill[white] (%.2f,%.2f) rectangle (%.2f,%.2f);\n' % (xtex_sq + grad_snake_dist + 0.01, ystart - (2 if ymin >= 0 else 1) * arrow_extra, xtex_sq - grad_snake_dist - 0.01, yend + (2 if ymax <= 0 else 1) * arrow_extra)
    if squiggle_below or squiggle_above:
      latexstr += '\\draw[gray!20!white,line width=3pt,decorate,decoration={snake,amplitude=0.4mm,segment length=3mm}] (%.2f, %.2f) -- (%.2f, %.2f);\n' % (xstart - (2 if xmin >= 0 else 1) * arrow_extra, ytex_sq, xend + (2 if xmax <= 0 else 1) * arrow_extra, ytex_sq)
    if squiggle_left or squiggle_right:
      latexstr += '\\draw[gray!20!white,line width=3pt,decorate,decoration={snake,amplitude=0.4mm,segment length=3mm}] (%.2f, %.2f) -- (%.2f, %.2f);\n' % (xtex_sq, ystart - (2 if ymin >= 0 else 1) * arrow_extra, xtex_sq, yend + (2 if ymax <= 0 else 1) * arrow_extra)
    
    for plot_idx, plot in enumerate(self._plots):
      if 'tex_labelloc' in plot and 'tex_label' in plot:
        param_str = plot['tex_color']
        xt = plot['x_labelloc']
        yt = plot['y_labelloc']
        if xt < xmin_sc:
          xt = xmin_sc
        if xt > xmax_sc:
          xt = xmax_sc
        if yt < ymin_sc:
          yt = ymin_sc
        if yt > ymax_sc:
          yt = ymax_sc
        if 'tex_labelpos' in plot and not (plot['tex_labelpos'] is None):
          param_str += ',' + plot['tex_labelpos']
        if not (self._uncoveridx is None):
          latexstr += '\\uncover<%d>{' % (self._uncoveridx + plot_idx)
        latexstr += '\\node[%s,fill=white] at (%.2f, %.2f) {%s};' % (param_str, xt, yt, plot['tex_label'])
        if not (self._uncoveridx is None):
          latexstr += '}'
        latexstr += '\n'

    def indent(text, ind, indentfirst=True):
      lines = text.split('\n')
      indented_lines = [
          (ind + line) if line != '' and (indentfirst or linenum > 0) else line
          for linenum, line in enumerate(lines)
      ]
      return '\n'.join(indented_lines)
    
    # add legend
    if self._addlegend:
      legendcontent = ''
      for plot_idx, plot in enumerate(self._plots):
        drawop = ''
        fillop = ''
        if 'tex_opacity' in plot:
          drawop = ',opacity=%.5g' % plot['tex_opacity']
          fillop = ',fill opacity=%.5g' % plot['tex_opacity']
        if 'tex_label' in plot:
          if 'tex_labelloc' in plot:
            continue
          line_str = ''
          if not (self._uncoveridx is None):
            line_str += '\\uncover<%d>{' % (self._uncoveridx + plot_idx)
          if plot['type'] == 'plot':
            param_str = plot['tex_color']
            if 'linewidth' in plot['kwarg']:
              param_str += ',line width=%.5gpt' % plot['kwarg']['linewidth']
            if 'tex_linestyle' in plot:
              param_str += ',' + plot['tex_linestyle']
            param_str += drawop
            marker_str = ''
            if 'tex_marker' in plot:
              marker_str = ' \\node[anchor=center,%s,fill=%s%s,minimum width=%.5gpt%s,inner sep=0pt] at (0.5,0) {};' % (plot['tex_marker'], plot['tex_color'], fillop, plot['tex_markersize'], (',minimum height=%.5gpt' % plot['tex_markersize'] if plot['tex_marker'] == 'diamond' else ''))
            line_str += '\\tikz[baseline={([yshift=-0.5ex]current bounding box.center)}]{\\draw[%s] (0,0) -- (1,0);%s \\node[anchor=center,circle,inner sep=0.5pt] at (%.2f,0) {}; \\node[anchor=center,circle,inner sep=0.5pt] at (%.2f,0) {};}' % (param_str, marker_str, - maxlinewidth / 2, 1 + maxlinewidth / 2)
          elif plot['type'] == 'scatter':
            line_str += '\\tikz[baseline={([yshift=-0.5ex]current bounding box.center)}]{\\node[anchor=center,%s,fill=%s%s,minimum width=%.5gpt%s,inner sep=0pt] at (0.5,0) {}; \\node[anchor=center,circle,inner sep=0.5pt] at (%.2f,0) {}; \\node[anchor=center,circle,inner sep=0.5pt] at (%.2f,0) {};}' % (plot['tex_marker'], plot['tex_color'], fillop, plot['tex_markersize'], (',minimum height=%.5gpt' % plot['tex_markersize'] if plot['tex_marker'] == 'diamond' else ''), - maxlinewidth / 2, 1 + maxlinewidth / 2)
          line_str += '~' + plot['tex_label']
          if not (self._uncoveridx is None):
            line_str += '}'
          if len(legendcontent) > 0:
            legendcontent += '\\\\\n'
          legendcontent += line_str
      if len(legendcontent) > 0:
        lwidth = max(3.5, (xmax_sc - xmin_sc) * 0.2) if self._legendwidth is None else self._legendwidth
        nodecontent = '\\begin{minipage}{%.2fcm}' % lwidth
        nodecontent += indent(legendcontent, '  ', False)
        nodecontent += '\n\\end{minipage}'
        rightcoord = xmax_sc - (grid_extra + snake_dist if squiggle_right else (2 * tick_size + maxlinewidth if (xmax <= 0) else 0))
        leftcoord = xmin_sc + (grid_extra + snake_dist if squiggle_left else (2 * tick_size + maxlinewidth if (xmin >= 0) else 0))
        topcoord = ymax_sc - (grid_extra + snake_dist if squiggle_above else (2 * tick_size + maxlinewidth + (gradient_size if out_of_range_above else 0) if (ymax <= 0) else 0))
        bottomcoord = ymin_sc + (grid_extra + snake_dist if squiggle_below else (2 * tick_size + maxlinewidth + (gradient_size if out_of_range_below else 0) if (ymin >= 0) else 0))
        locstr = 'below left'
        locx = rightcoord
        locy = topcoord
        if not (self._legendlocation is None):
          if self._legendlocation == 'upper right':
            pass
          elif self._legendlocation == 'upper left':
            locstr = 'below right'
            locx = leftcoord
            locy = topcoord
          elif self._legendlocation == 'lower right':
            locstr = 'above left'
            locx = rightcoord
            locy = bottomcoord
          elif self._legendlocation == 'lower left':
            locstr = 'above right'
            locx = leftcoord
            locy = bottomcoord
          elif self._legendlocation == 'center left':
            locstr = 'right'
            locx = leftcoord
            locy = (topcoord + bottomcoord) / 2
          elif self._legendlocation == 'center right':
            locstr = 'left'
            locx = rightcoord
            locy = (topcoord + bottomcoord) / 2
          elif self._legendlocation == 'lower center':
            locstr = 'above'
            locx = (leftcoord + rightcoord) / 2
            locy = bottomcoord
          elif self._legendlocation == 'upper center':
            locstr = 'below'
            locx = (leftcoord + rightcoord) / 2
            locy = topcoord
          elif self._legendlocation == 'center':
            locstr = ''
            locx = (leftcoord + rightcoord) / 2
            locy = (topcoord + bottomcoord) / 2
        if locstr != '':
          locstr = ',' + locstr
        latexstr += '\\node[draw=black,fill=white,inner sep=0.2cm%s] at (%.2f, %.2f) {%s};\n' % (locstr, locx, locy, nodecontent)

    if not (self._tex_plttitle is None):
      xloc = (xmin_sc + xmax_sc) / 2
      yloc = ymax_sc + arrow_extra + (grid_extra + snake_dist if squiggle_above else 0) + (0.2 if ymax <= 0 else 0)
      latexstr += '\\node[above] at (%.2f, %.2f) {%s};\n' % (xloc, yloc, self._tex_plttitle)

    if self._codelength >= 1:
      latexstr = '\\begin{tikzpicture}[>={Latex[length=1.5mm,width=1.5mm]}]\n' + indent(latexstr, '  ') + '\\end{tikzpicture}\n'
    if self._codelength == 2:
      latexstr = (
        '\\documentclass[tikz,border=2mm]{standalone}\n\n'
        + '\\usepackage[ngerman, english]{babel} % main language last\n\\usepackage{amsmath}\n\\usepackage{amssymb}\n'
        + '\\usepackage{bbm}\n'
        + '\\usepackage{pgfplots}\n\\usetikzlibrary{arrows.meta,patterns,shapes,positioning,decorations.pathmorphing,fadings}\n\\pgfplotsset{compat=1.8}\n'
        + '\\usepackage{hyperref}\n'
        + '\\usepackage{lmodern} % for monospace\n\\usepackage[LGR,T1]{fontenc}\n\\usepackage{mathpazo} % for serif and maths\n'
        + '\n% ----------------- Define colors\n\\definecolor{tumBlue}{RGB}{0,101,189} % #0065bd\n\\definecolor{tumDarkBlue}{RGB}{0,82,147} % #005293\n\\definecolor{tumLightBlue}{RGB}{100,160,200} % #64a0c8\n\\definecolor{tumLighterBlue}{RGB}{152,198,234} % #98c6ea\n\\definecolor{tumOrange}{RGB}{227,114,34} % #e37222\n\\definecolor{tumGreen}{RGB}{162,173,0} % #a2ad00\n\\definecolor{commentpurple}{RGB}{102, 0, 102} % #660066\n\\colorlet{sectionblue}{tumBlue}\n\\definecolor{linkred}{RGB}{127,0,0} % #7f0000\n'
        + '\n'.join(['\\definecolor{rainbow%s}{RGB}{%s}' % (chr(cidx + ord('a')), col) for cidx, col in enumerate(self._rainbowcolors)]) + '\n'
        + '\n' + """% ----------------- Define new standard math operators
\\makeatletter
\\def\\moverlay{\\mathpalette\\mov@rlay}
\\def\\mov@rlay#1#2{\\leavevmode\\vtop{%
   \\baselineskip\\z@skip \\lineskiplimit-\\maxdimen
   \\ialign{\\hfil$\\m@th#1##$\\hfil\\cr#2\\crcr}}}
\\newcommand{\\charfusion}[3][\\mathord]{
    #1{\\ifx#1\\mathop\\vphantom{#2}\\fi
        \\mathpalette\\mov@rlay{#2\\cr#3}
      }
    \\ifx#1\\mathop\\expandafter\\displaylimits\\fi}
\\makeatother

\\newcommand{\\cupdot}{\\charfusion[\\mathbin]{\\cup}{\\cdot}}
\\newcommand{\\bigcupdot}{\\charfusion[\\mathop]{\\bigcup}{\\cdot}}

\\newcommand{\\midd}[1]{\\mathrel{}\\middle#1\\mathrel{}}
"""
        + '\n% ----------------- Define link colors\n\\urlstyle{same}\n\\hypersetup{\n    colorlinks=true,\n    allcolors=.,\n    urlcolor=linkcolor,\n    citecolor=linkcolor,\n    linkcolor=linkcolor,\n}\n'
        + '\n' + """\\newcommand{\\notleftright}{\\mathrel{\\ooalign{$\\leftrightarrow$\\cr\\hidewidth$/$\\hidewidth}}}

\\DeclareMathOperator{\\VAR}{Var}
\\DeclareMathOperator{\\COV}{Cov}
\\DeclareMathOperator{\\BIN}{Bin}
\\DeclareMathOperator{\\HYP}{Hyp}
\\DeclareMathOperator{\\GEO}{Geo}
\\DeclareMathOperator{\\POI}{Poi}
\\DeclareMathOperator{\\EXPD}{Exp}
\\DeclareMathOperator{\\ORD}{ord}
\\DeclareMathOperator{\\KGV}{kgV}
\\DeclareMathOperator{\\GGT}{ggT}
\\DeclareMathOperator{\\BETAD}{B}
\\DeclareMathOperator{\\GL}{GL}
\\DeclareMathOperator{\\SL}{SL}
\\DeclareMathOperator{\\PSL}{PSL}
\\DeclareMathOperator{\\BR}{br}
\\DeclareMathOperator{\\KERN}{ker}
\\DeclareMathOperator{\\IMAG}{im}
\\DeclareMathOperator{\\Idd}{id}
\\DeclareMathOperator{\\AUT}{Aut}
\\DeclareMathOperator{\\INN}{Inn}
\\DeclareMathOperator{\\SGN}{sgn}
\\DeclareMathOperator{\\INT}{Int}
\\DeclareMathOperator{\\EXT}{Ext}
\\DeclareMathOperator{\\RE}{Re}
\\DeclareMathOperator{\\IM}{Im}
\\DeclareMathOperator{\\LOG}{Log}
\\DeclareMathOperator{\\arcosh}{arcosh}
\\DeclareMathOperator{\\ACCESS}{access}
\\DeclareMathOperator{\\DIST}{dist}
\\DeclareMathOperator{\\POLYLOG}{Li}
\\DeclareMathOperator{\\RANK}{rank}
\\DeclareMathOperator{\\CONV}{conv}
\\newcommand{\\hpipe}{\\rotatebox[origin=c]{90}{$|$}}

\\newcommand{\\conv}[1] {\\CONV\\left(#1\\right)}
\\newcommand{\\rank}[1] {\\RANK\\left(#1\\right)}
\\newcommand{\\access}[2] {\\ACCESS\\left(#1,#2\\right)}
\\newcommand{\\Log}[1] {\\LOG\\left(#1\\right)}
\\newcommand{\\rpart}[1] {\\RE\\left(#1\\right)}
\\newcommand{\\ipart}[1] {\\IM\\left(#1\\right)}
\\newcommand{\\sgn}[1] {\\SGN\\left(#1\\right)}
\\newcommand{\\inn}[1] {\\INN\\left(#1\\right)}
\\newcommand{\\aut}[1] {\\AUT\\left(#1\\right)}
\\newcommand{\\gen}[1] {\\left<#1\\right>}
\\newcommand{\\cen}[1] {Z\\left(#1\\right)}
\\newcommand{\\gl}[2] {\\GL_{#1}\\left(#2\\right)}
\\newcommand{\\specl}[2] {\\SL_{#1}\\left(#2\\right)}
\\newcommand{\\psl}[2] {\\PSL_{#1}\\left(#2\\right)}
\\newcommand{\\kgv}[1] {\\KGV\\left(#1\\right)}
\\newcommand{\\ggt}[1] {\\GGT\\left(#1\\right)}
\\newcommand{\\ord}[1] {\\ORD\\left(#1\\right)}
\\newcommand{\\kernel}[1] {\\KERN\\left(#1\\right)}
\\newcommand{\\imag}[1] {\\IMAG\\left(#1\\right)}
\\newcommand{\\pPrb}[1] {P\\left[#1\\right]}
\\newcommand{\\Prb}[1] {\\mathbb{P}\\left[#1\\right]}
\\newcommand{\\Prbc}[2] {\\mathbb{P}_{#1}\\left[#2\\right]}
\\newcommand{\\Prbcs}[2] {\\mathbb{P}^{#1}\\left[#2\\right]}
\\newcommand{\\Prbcc}[3] {\\mathbb{P}_{#1}^{#2}\\left[#3\\right]}
\\newcommand{\\bPrb}[1] {\\mathbf{P}\\left[#1\\right]}
\\newcommand{\\bPrbc}[2] {\\mathbf{P}_{#1}\\left[#2\\right]}
\\newcommand{\\bPrbcs}[2] {\\mathbf{P}^{#1}\\left[#2\\right]}
\\newcommand{\\bPrbcc}[3] {\\mathbf{P}_{#1}^{#2}\\left[#3\\right]}
\\newcommand{\\Ex}[1] {\\mathbb{E}\\left[#1\\right]}
\\newcommand{\\Exc}[2] {\\mathbb{E}_{#1}\\left[#2\\right]}
\\newcommand{\\Excc}[3] {\\mathbb{E}_{#1}^{#2}\\left[#3\\right]}
\\newcommand{\\bEx}[1] {\\mathbf{E}\\left[#1\\right]}
\\newcommand{\\bExc}[2] {\\mathbf{E}_{#1}\\left[#2\\right]}
\\newcommand{\\bExcc}[3] {\\mathbf{E}_{#1}^{#2}\\left[#3\\right]}
\\newcommand{\\Var}[1] {\\VAR\\left[#1\\right]}
\\newcommand{\\Cov}[2] {\\COV\\left[#1,#2\\right]}
\\newcommand{\\Bin}[3] {\\BIN_{#1,#2}\\left(#3\\right)}
\\newcommand{\\Hyp}[4] {\\HYP_{#1,#2,#3}\\left(#4\\right)}
\\newcommand{\\Geo}[1] {\\GEO_{\\geq 0}\\left(#1\\right)}
\\newcommand{\\Geob}[1] {\\GEO_{\\geq 1}\\left(#1\\right)}
\\newcommand{\\Betad}[2] {\\BETAD\\left(#1, #2\\right)}
\\newcommand{\\Poi}[2] {\\POI_{#1}\\left(#2\\right)}
\\newcommand{\\Expd}[1] {\\EXPD\\left(#1\\right)}
\\newcommand{\\Polylog}[2] {\\POLYLOG_{#1}\\left(#2\\right)}
\\newcommand{\\br}[1] {\\BR\\left(#1\\right)}
\\newcommand{\\dx}[1] {\\;\\mathrm{d}#1}
\\newcommand{\\mudx}[2] {\\;#1\\left(\\mathrm{d}#2\\right)}
\\newcommand{\\dmux}[2] {\\;\\mathrm{d}#1\\left(#2\\right)}
\\newcommand{\\dlx}[1] {\\textrm{d}_{#1}}
\\newcommand{\\plx}[1] {\\partial_{#1}}
\\newcommand{\\du} {\\textrm{d}}
\\newcommand{\\dufrac}[1] {\\frac{\\textrm{d}}{\\textrm{d}#1}}
\\newcommand{\\dufracc}[2] {\\frac{\\textrm{d}#1}{\\textrm{d}#2}}
\\newcommand{\\partiald} {\\textrm{d}}
\\newcommand{\\interior}[1] {\\INT\\left(#1\\right)}
\\newcommand{\\exterior}[1] {\\EXT\\left(#1\\right)}
\\newcommand{\\abs}[1] {\\left|#1\\right|}
\\newcommand{\\norm}[1] {\\left\\lVert #1\\right\\rVert}
\\newcommand{\\WD}[2] {\\mathrm{W}_1\\left(#1,#2\\right)}
\\newcommand{\\bbC} {\\mathbb{C}}
\\newcommand{\\bbP} {\\mathbb{P}}
\\newcommand{\\bbE} {\\mathbb{E}}
\\newcommand{\\bbF} {\\mathbb{F}}
\\newcommand{\\bbH} {\\mathbb{H}}
\\newcommand{\\bbQ} {\\mathbb{Q}}
\\newcommand{\\bbR} {\\mathbb{R}}
\\newcommand{\\bbL} {\\mathbb{L}}
\\newcommand{\\bbN} {\\mathbb{N}}
\\newcommand{\\bbZ} {\\mathbb{Z}}
\\newcommand{\\frA} {\\mathfrak{A}}
\\newcommand{\\frF} {\\mathfrak{F}}
\\newcommand{\\frB} {\\mathfrak{B}}
\\newcommand{\\frD} {\\mathfrak{D}}
\\newcommand{\\frL} {\\mathfrak{L}}
\\newcommand{\\frM} {\\mathfrak{M}}
\\newcommand{\\frP} {\\mathfrak{P}}
\\newcommand{\\frS} {\\mathfrak{S}}
\\newcommand{\\calA} {\\mathcal{A}}
\\newcommand{\\calB} {\\mathcal{B}}
\\newcommand{\\calC} {\\mathcal{C}}
\\newcommand{\\calT} {\\mathcal{T}}
\\newcommand{\\calF} {\\mathcal{F}}
\\newcommand{\\calG} {\\mathcal{G}}
\\newcommand{\\calH} {\\mathcal{H}}
\\newcommand{\\calE} {\\mathcal{E}}
\\newcommand{\\calL} {\\mathcal{L}}
\\newcommand{\\calM} {\\mathcal{M}}
\\newcommand{\\calP} {\\mathcal{P}}
\\newcommand{\\calN} {\\mathcal{N}}
\\newcommand{\\calO} {\\mathcal{O}}
\\newcommand{\\calU} {\\mathcal{U}}
\\newcommand{\\calV} {\\mathcal{V}}
\\newcommand{\\boldE} {\\boldsymbol{E}}
\\newcommand{\\boldP} {\\boldsymbol{P}}
\\newcommand{\\boldQ} {\\boldsymbol{Q}}
\\newcommand{\\bE} {\\mathbf{E}}
\\newcommand{\\bP} {\\mathbf{P}}
\\newcommand{\\bQ} {\\mathbf{Q}}
\\newcommand{\\call} {\\ell}
\\newcommand{\\compl} {\\mathbf{c}}
\\newcommand{\\ivar} {\\mathrm{\\mathbf{i}}}
\\newcommand{\\1} {\\mathbbm{1}}
\\newcommand{\\centralisator}[2] {\\calC_{#1}\\left(#2\\right)}
\\newcommand{\\normalisator}[2] {\\calN_{#1}\\left(#2\\right)}
\\newcommand{\\dblbrack}[1] {\\left\\llbracket #1 \\right\\rrbracket}
\\newcommand{\\polyring}[2] {#1 \\left[ #2 \\right]}
\\newcommand{\\potring}[2] {#1 \\left\\llbracket #2 \\right\\rrbracket}
\\newcommand{\\landau}[1] {\\calO\\left(#1\\right)}
\\newcommand{\\taylorc}[2] {\\left[z^{#1}\\right] #2}
\\newcommand{\\dist}[2] {\\DIST\\left(#1, #2\\right)}
\\newcommand{\\indic}[1] {\\mathbbm{1}_{#1}}
\\DeclareMathOperator*{\\argmax}{arg\\,max}
\\DeclareMathOperator*{\\argmin}{arg\\,min}
\\DeclareMathOperator{\\tr}{tr}
\\newcommand{\\divides}{\\mathrel{}\\mid\\mathrel{}}
\\newcommand{\\ndivides}{\\mathrel{}\\nmid\\mathrel{}}
\\newcommand{\\mmod}{\\mathrel{}\\operatorname{mod}\\mathrel{}}
\\newcommand{\\stickman}[2] {\\begin{scope}[shift={#1}]
  \\draw [#2] (-0.2, -0.5) -- (0,-0.25) -- (0,0.25);
  \\draw [#2] (0.2, -0.5) -- (0,-0.25);
  \\draw [#2] (-0.2, 0.15) -- (0,-0.1);
  \\draw [#2] (0.2, 0.15) -- (0,-0.1);
  \\fill [#2] (0,0.25) circle (0.125);
\\end{scope}}
\\newcommand*\\circledchar[1]{\\tikz[baseline=(char.base)]{
  \\node[shape=circle,draw,inner sep=1pt,outer sep=1pt] (char) {#1};}}
"""
        + '\n\\begin{document}\n\n'
        + latexstr
        + '\n\\end{document}\n'
      )
    if latexstr[-1] == '\n':
      latexstr = latexstr[:-1]

    if not print_result:
      return latexstr
    
    if self._savetotexfile is None:
      print_box('start of plot' + ('' if self._plttitle is None else ': ' + self._plttitle))
      print(latexstr)
      print_box('end of plot' + ('' if self._plttitle is None else ': ' + self._plttitle))
    else:
      with open(self._savetotexfile, 'w', encoding='utf-8') as f:
        f.write(latexstr)

  # display the plot
  # mode = 0: open matplotlib window and print LaTeX code to console
  # mode = 1: print LaTeX code only
  # mode = 2: open matplotlib window only
  # clear: whether to clear the current plot
  def show(self, mode: int = 0, clear: bool = True) -> None:
    if mode == 0 or mode == 1:
      self.show_tex()
    if mode == 0 or mode == 2:
      self.show_gui()
    if clear:
      self.reset()

  # write the current plot directly to the file given by filename as a standalong TeX file which can be compiled right away
  # no need to use tex_code_length() before calling this function 
  # mode and clear as in show(), but default mode is 1 in this case
  def write_plot_to_file(self, filename: str, mode: int = 1, clear: bool = True) -> None:
    prevfilename = self._savetotexfile
    prevcodelength = self._codelength
    self._savetotexfile = filename
    self._codelength = 2
    self.show(mode, clear)
    self._savetotexfile = prevfilename
    self._codelength = prevcodelength

  # reset the current plot
  def reset(self) -> None:
    self._axis_modes = {}
    self._axes_at_lower_bounds = False
    self._log_axes = {}
    self._plots = []
    self._savetotexfile = None
    self._uncoveridx = None
    self._xticks = None
    self._yticks = None
    self._xlimits = None
    self._ylimits = None
    self._xscale = None
    self._yscale = None
    self._texxlimits = None
    self._texylimits = None
    self._width = None
    self._height = None
    self._plttitle = None
    self._pltxlab = None
    self._pltylab = None
    self._tex_plttitle = None
    self._tex_pltxlab = None
    self._tex_pltylab = None
    self._addlegend = False
    self._showgrid = False
    self._legendlocation = None
    self._legendwidth = None
    self._bggridarrowextra = False
    self._equalaxisscale = False
    self._axislwdith = None
    self._gridlwidth = None

if __name__ == '__main__':
  # print(plt.rcParams['lines.markersize'])
  # create some sample plots
  num_points = 40
  x_opts = [
    np.linspace(-20, -15, num_points),
    np.linspace(-2.5, 2.5, num_points),
    np.linspace(0, 5, num_points),
    np.linspace(0.5, 5.5, num_points),
    np.linspace(15, 20, num_points)
  ]
  y_opts = [
    lambda shift: np.vectorize(lambda x: np.sin(x + shift) - 3),
    lambda shift: np.vectorize(lambda x: np.sin(x + shift)),
    lambda shift: np.vectorize(lambda x: np.sin(x + shift) + 1),
    lambda shift: np.vectorize(lambda x: np.sin(x + shift) + 1.1),
    lambda shift: np.vectorize(lambda x: np.sin(x + shift) + 3)
  ]
  x_choice = 3
  y_choice = 4
  lplt = LatexPlot()
  # lplt.matplotlib_live_mode(True)
  x = x_opts[x_choice]
  # lplt.fill_between(x, 2.5, 3, alpha=0.2)
  lplt.fill_between(x, y_opts[y_choice](0)(x), alpha=0.5)
  lplt.fill([4, 5, 4.5], [2.4, 2.5, 3], alpha=0.5)
  # lplt.plot([-3, -1, 1, 3], [1, -2, 2, -1]) # for x_choice, y_choice = 1, 1
  # lplt.plot([-18, -17], [-5, -1]) # for x_choice, y_choice = 0, 0
  lplt.plot([-0.1, 1, 2, 3, 4, 4.5, 6.5], [2.45, 3, 5, 3, 1, 1, 5], linewidth=3, label='a line', tex_label='a line $\\calL$', marker='D', labellocation=0, labelposition='below right=-0.5mm and 2mm') # for x_choice, y_choice = 3, 4
  lplt.plot([-0.1, 1, 2, 4, 4.5, 6.5], [2.45, 3, 5, 1, 1, 5], linewidth=1, label='the same line', labellocation=0.2, labelposition='below right=1.5mm') # for x_choice, y_choice = 3, 4
  # lplt.plot([-0.1, 1, 2, 3, 4, 4.5, 6.5], [0.45, 1, 3, 1, -1, -1, 3], linewidth=3, label='a line') # for x_choice, y_choice = 3, 2
  # lplt.plot([-0.1, 1, 2, 4, 4.5, 6.5], [0.45, 1, 3, -1, -1, 3], linewidth=1, label='the same line') # for x_choice, y_choice = 3, 2
  # supported marker values: "o", "^", "s", "p", "H", "8", "*", "D"
  lplt.scatter(x, y_opts[y_choice](0)(x), label='scatter')
  for param in np.linspace(0, 1, 5):
    y = y_opts[y_choice](param)(x)
    if param >= 0.49 and param <= 0.51:
      lplt.plot(x, y, linewidth=2, color=param, label=('graph %.5g' % param), marker='s')
    else:
      lplt.plot(x, y, linewidth=2, color=param, label=('graph %.5g' % param))
  lplt.title('Test plot') # , 'Test plot $\\calP$')
  lplt.xlabel('$x$', '$x \\in \\bbR$')
  lplt.ylabel('$y$') # , '$y \\in \\bbR$')
  # lplt.yscale('log', nonpositive='mask')
  # lplt.xlim((0, 5.5)) # for x_choice, y_choice = 3, 2
  # lplt.ylim((0, 2)) # for x_choice, y_choice = 3, 2
  lplt.xlim((0, 5.5)) # for x_choice, y_choice = 3, 4
  lplt.ylim((2, 4)) # for x_choice, y_choice = 3, 4
  # lplt.ylim((-4, -2)) # for x_choice, y_choice = 0, 0
  # lplt.ylim((-1, 1)) # for x_choice, y_choice = 1, 1
  # lplt.xlim((-2.5, 2.5)) # for x_choice, y_choice = 1, 1
  lplt.legend()
  lplt.addgrid()
  # lplt.tex_grid_arrow_extra(True)
  # lplt.tex_axis_grid_linewidth(2, 1)
  # lplt.show(0)
  lplt.write_plot_to_file('plottests/plottest_%d_%d.tex' % (x_choice, y_choice), 0)
