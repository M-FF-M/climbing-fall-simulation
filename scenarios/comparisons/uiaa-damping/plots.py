"""Plot recorded UI frames and native solver steps. Run compare.py first."""
import matplotlib
matplotlib.use('Agg')
import matplotlib.pyplot as plt
import numpy as np

from compare import HERE, at, trace

RED, BLUE, GREEN, INK = '#ba4223', '#1563a2', '#00846f', '#223449'
plt.rcParams.update({
    'font.size': 10, 'text.color': INK, 'axes.labelcolor': INK,
    'axes.spines.top': False, 'axes.spines.right': False, 'axes.edgecolor': '#a5b3c2',
    'xtick.color': INK, 'ytick.color': INK, 'legend.frameon': False,
    'legend.fontsize': 9, 'lines.linewidth': 1.8, 'axes.titleweight': 'bold',
    'axes.titlepad': 10, 'path.simplify': False,
})


def panel(ax, title, y, x='Time after release (s)'):
    ax.set_title(title, loc='left')
    ax.set(xlabel=x, ylabel=y)
    ax.grid(axis='y', color='#dee6ed', linewidth=.8)
    ax.set_axisbelow(True)


def save(fig, name, note):
    fig.text(.055, .018, note, fontsize=9, color='#405969')
    fig.tight_layout(rect=(0, .04, 1, 1), h_pad=2.2, w_pad=1.5)
    fig.savefig(HERE / name, dpi=155)
    plt.close(fig)


def catches():
    frames = np.genfromtxt(HERE / 'frames.csv', names=True, delimiter=',')
    fig, grid = plt.subplots(2, 2, figsize=(11.6, 7.3))
    for ax, seed, cases in zip(grid[0], (11, 12), [('primary', 'secondary'), ('otherlo', 'other')]):
        panel(ax, f'Release {seed}   ·   Rope force', 'Spatial mean (kN)')
        for name, damping, color in zip(cases, (.02, .04), (RED, BLUE)):
            d = trace(name)
            f = frames[(frames['seed'] == seed) & (frames['damping_Ns'] == damping)]
            ax.plot(d.t, d.mean / 1000, color=color, label=f'{damping} N·s')
            ax.scatter(f['t_s'], f['rope_N'] / 1000, s=35, c=color, edgecolors='white', zorder=4)
        ax.set(xlim=(1.017, 1.18), ylim=(2.8, 9.0), xticks=np.arange(1.025, 1.18, .025))
        ax.legend(loc='lower right', ncol=2)
    ax, check = grid[1]
    d = trace('primary')
    panel(ax, 'Release 11   ·   Where tension drops', 'Force (kN)')
    ax.plot(d.t, d.climber / 1000, color=GREEN, lw=1.15, label='Climber end')
    ax.plot(d.t, d.mean / 1000, color=RED, label='Spatial mean')
    ax.plot(d.t, d.anchor / 1000, color=INK, lw=1.15, label='Fixed end')
    ax.set(xlim=(1.071, 1.129), ylim=(3.6, 8.4))
    ax.legend(loc='lower left', ncol=3, columnspacing=1.1)
    panel(check, 'Release 11   ·   Same history through the split', 'Spatial mean (kN)')
    for name, label, color, style in [
        ('primary', '10 µs throughout', RED, '-'),
        ('late', '5 µs after split', BLUE, '-'),
        ('win100', '5 µs for 1 ms only', INK, '--'),
    ]:
        t = trace(name)
        check.plot(t.t, t.mean/1000, style, color=color, label=label, lw=2.4 if name == 'late' else 1.5)
    check.axvline(1.08822, ymin=.26, color='#6f8493', lw=1, ls=':')
    check.text(1.089, 8.52, 'Split', fontsize=9)
    check.set(xlim=(1.071, 1.129), ylim=(4.3, 8.95))
    check.legend(loc='lower left', ncol=2, columnspacing=1)
    save(fig, 'catch.png', 'Dots show WebAssembly at 40 FPS over native traces.'
         '   The lower panels use 0.02 N·s.   All forces are instantaneous.')


def burst():
    d, refined = trace('primary'), trace('late')
    fig, axes = plt.subplots(2, 1, figsize=(10, 5.9))
    x = 'Time since the segment split (ms)'
    panel(axes[0], 'Rope speed through the carabiner', 'Speed (m/s)', x)
    panel(axes[1], 'Where the stretch goes at 10 µs', 'Change (mm)', x)
    for data, color, label in [(d, RED, '10 µs'), (refined, BLUE, '5 µs after split')]:
        axes[0].plot((data.t - 1.08822)*1000, data.speed, color=color, label=label, lw=1.2)
    i = at(d, 1.08822)
    for values, color, label in [
        (d.z_m, RED, 'Recovering element'),
        (d.extension, INK, 'Whole rope'),
        (d.extension-d.z_m, GREEN, 'Fast spring'),
    ]:
        axes[1].plot((d.t-d.t[i])*1000, (values-values[i])*1000, color=color, label=label)
    axes[1].set_ylim(-150, 195)
    for ax in axes:
        ax.set_xlim(-.5, 7)
        ax.axvline(0, color='#6f8493', lw=1, ls=':')
        ax.legend(loc='upper left', bbox_to_anchor=(.08, 1))
    save(fig, 'passage.png', 'Release 11 with 0.02 N·s bend damping. The split occurs at 1.08822 s.'
         '   Extension changes are summed over the entire rope.')


if __name__ == '__main__':
    catches()
    burst()
