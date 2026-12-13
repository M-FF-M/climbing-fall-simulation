"""Draw the first catch on the common millisecond clock from study.py."""
import csv

import matplotlib
matplotlib.use('Agg')
import matplotlib.pyplot as plt
from matplotlib.patches import Patch
from matplotlib.ticker import MultipleLocator
import numpy as np

from study import HERE, read


def plot():
    with (HERE / 'step-sizes.csv').open() as f:
        blocks = {r['id']: r['refined_intervals_s'].split() for r in csv.DictReader(f)
                  if r['step_us'] == '10' and r['mode'] == 'watch8'}
    cases = [
        ('u11-70-02', 'Release 11   ·   70 segments   ·   0.02 N·s'),
        ('u12-70-04', 'Release 12   ·   70 segments   ·   0.04 N·s'),
        ('u12-140-04', 'Release 12   ·   140 segments   ·   0.04 N·s'),
        ('ift4', 'IFT 4 fit   ·   difference from the 5 µs reference'),
    ]
    styles = [
        ('base', '10 µs', '#bb4a36', '-', 2.2),
        ('loaded', 'One 1 ms block at ≥ 1 kN', '#8861ab', '-.', 1.8),
        ('watch8', 'Renew while Q ≥ 0.08', '#008679', '-', 3.2),
        ('half', '5 µs throughout', '#152740', '--', 1.4),
    ]
    fig, grid = plt.subplots(2, 2, figsize=(11.2, 6.7), sharex=True)
    for ax, (key, title) in zip(grid.flat, cases):
        diff = key == 'ift4'
        ref = np.asarray(read(key, 'half')['frames'])[:, 0]
        t = np.arange(1, len(ref) + 1) / 1000
        for pair in blocks[key]:
            start, end = map(float, pair.split('-'))
            ax.axvspan(start, end, color='#d7efea', lw=0)
        for mode, label, colour, line, width in styles:
            f = np.asarray(read(key, mode)['frames'])[:, 0]
            y = f - ref if diff else f / 1000
            ax.plot(t, y, color=colour, lw=width, ls=line, label=label)
        ax.set_title(title, fontsize=11, loc='left', pad=9)
        ax.set_xlim(1.015, 1.182)
        ax.set_ylim((-400, 115) if diff else (2, 9.1))
        ax.set_ylabel('Mean force difference (N)' if diff else 'Mean force (kN)')
        ax.xaxis.set_major_locator(MultipleLocator(0.025))
        ax.grid(axis='y', color='#8796a5', alpha=.28)
        ax.spines[['top', 'right']].set_visible(False)
    for ax in grid[1]:
        ax.set_xlabel('Time from release (s)')
    lines, labels = grid[0, 0].get_legend_handles_labels()
    fig.legend(lines + [Patch(color='#d7efea')], labels + ['Refined intervals'],
               loc='upper center', ncol=5, frameon=False, fontsize=9.6, columnspacing=1.35)
    fig.subplots_adjust(left=.077, right=.985, bottom=.095, top=.87, wspace=.23, hspace=.30)
    fig.savefig(HERE / 'comparison.png', dpi=135, bbox_inches='tight')
    plt.close(fig)


if __name__ == '__main__':
    plot()
