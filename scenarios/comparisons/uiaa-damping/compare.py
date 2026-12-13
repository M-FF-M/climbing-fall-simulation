"""Reproduce the two UIAA force dips and the time-step controls in README.md."""
from concurrent.futures import ThreadPoolExecutor
import csv
import json
from pathlib import Path
import subprocess
import sys
from types import SimpleNamespace

import numpy as np

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
WORK = ROOT / 'target' / 'uiaa-damping'
OBSERVER = ROOT / 'target/release/examples' / ('uiaa_trace.exe' if sys.platform == 'win32' else 'uiaa_trace')

# Last shared 10 µs step, subdivision, optional last refined step.
# Each intervention time is fixed from the original mesh counts. It is
# deliberately specific to the saved release, not a solver recommendation.
SPLIT = 108822
CONTROL_SPLIT = 104765
CASES = {
    'primary': (11, 0.02), 'secondary': (11, 0.04),
    'otherlo': (12, 0.02), 'other': (12, 0.04),
    'finer': (11, 0.02, 0, 2), 'finest': (11, 0.02, 0, 4),
    'secfine': (11, 0.04, 0, 2), 'otherfine': (12, 0.04, 0, 2),
    'fixed': (11, 0.02, SPLIT - 1, 'fixed'),
    'late': (11, 0.02, SPLIT, 2), 'fork4': (11, 0.02, SPLIT, 4),
    'win1': (11, 0.02, SPLIT, 2, SPLIT + 1),
    'win100': (11, 0.02, SPLIT, 2, SPLIT + 100),
    'altwin100': (12, 0.04, CONTROL_SPLIT, 2, CONTROL_SPLIT + 100),
}


def run(name):
    """The two damping values for each seed reuse one resolved JSON file."""
    seed, damping, *args = CASES[name]
    release = HERE / ('release.json' if seed == 11 else 'control.json')
    scenario = json.loads(release.read_text())
    assert scenario['run']['step_s'] == 1e-5 and scenario['run']['force_average_s'] == .05
    scenario['rope']['material']['transverse_damping_N_s'] = damping
    source = WORK / (name + '.json')
    source.write_text(json.dumps(scenario))
    with (WORK / (name + '.csv')).open('wb') as out:
        subprocess.run([OBSERVER, source, *map(str, args)], stdout=out, check=True)


def trace(name):
    path = WORK / (name + '.csv')
    with path.open() as f:
        keys = next(f).strip().split(',')
        data = np.loadtxt(f, delimiter=',')
    assert np.isfinite(data).all() and (np.diff(data[:, 0]) > 0).all()
    return SimpleNamespace(**dict(zip(keys, data.T)))


def at(d, time):
    i = d.t.searchsorted(time)
    assert abs(d.t[i] - time) < 1e-10
    return i


def check_frames(d, frames):
    # The body average is a trailing window of 5000 accepted loads. Begin
    # comparisons only when all 50 ms of history are inside the trace.
    rows = frames[frames['t_s'] >= .975]
    indices = [at(d, t) for t in rows['t_s']]
    avg = [d.body[i-4999:i+1].mean() for i in indices]
    native = [d.mean[indices], d.climber[indices], d.body[indices], avg]
    fields = ['rope_N', 'end_N', 'body_N', 'average_N']
    errors = [max(abs(a - rows[k])) for a, k in zip(native, fields)]
    print('Maximum native/Wasm differences in N', dict(zip(fields, map(float, errors))))
    assert max(errors) < 5


def compare():
    frames = np.genfromtxt(HERE / 'frames.csv', names=True, delimiter=',')
    records = []
    for name, (seed, damping, *args) in CASES.items():
        d = trace(name)
        if not args:
            check_frames(d, frames[(frames['seed'] == seed) & (frames['damping_Ns'] == damping)])
        elif args[0]:
            # Compare every observed column through the last common step.
            base = trace('primary' if seed == 11 else 'other')
            n = at(base, args[0] / 100000) + 1
            for key, values in vars(base).items():
                np.testing.assert_array_equal(values[:n], vars(d)[key][:n])
        # Do not present the maximum of the short fixed-mesh probe as a catch.
        bottom = np.flatnonzero(d.vy >= 0)
        low = bottom[0] if len(bottom) else None
        peak = int(np.argmax(d.mean[:low])) if low else None
        records.append([name, seed, damping, *args, *([''] * (3 - len(args))),
                        round(d.mean[at(d, 1.1)], 3), d.t[peak] if low else '',
                        round(d.mean[peak], 3) if low else '', d.t[low] if low else ''])
    with (HERE / 'summary.csv').open('w', newline='') as f:
        writer = csv.writer(f, lineterminator='\n')
        writer.writerow(['case', 'seed', 'damping_Ns', 'after_step', 'subdivision',
                         'until_step', 'mean_1.100s_N', 'peak_time_s', 'peak_mean_N', 'bottom_s'])
        writer.writerows(records)


def diagnose():
    # Keep one small, unfiltered excerpt. The larger CSVs stay outside Git.
    d = trace('primary')
    start, stop = at(d, 1.08822), at(d, 1.095)
    assert d.n1[start] == d.n1[start-1] + 1
    assert not d.forced.any() and max(d.steps) == 1
    assert np.ptp(d.soft_m[start:stop+1]) < 1e-8
    u = d.speed[start:stop+1]
    peaks = np.flatnonzero((u[1:-1] > u[:-2]) & (u[1:-1] > u[2:])) + 1
    print('Slip maxima and mean frequency (Hz)', len(peaks),
          (len(peaks)-1) / np.ptp(d.t[start+peaks]))
    peak = d.mean.argmax()
    trough = peak + d.mean[peak:at(d, 1.12)].argmin()
    for i in [start-1, start, peak, stop, trough]:
        print('t, mean, extension, internal, vertical speed',
              d.t[i], d.mean[i], d.extension[i], d.z_m[i], d.vy[i])
    # Check one shortening step independently against the measured change in
    # the donor's mean retarded strain, using its softened stiffness.
    m = json.loads((HERE / 'release.json').read_text())['rope']['material']
    j = at(d, 1.09280)
    rate = (d.in_strain[j] - d.in_strain[j-1]) / 1e-5
    factor = 1 + m['b_s'] * max(-rate, 0)
    tension = m['K_N'] * (d.in_strain[j] - d.in_z[j]) ** m['p']
    dz = 1e-5 * factor / m['tau_s'] * (tension / m['Kr1_N'] - d.in_z[j])
    print('Strain rate, multiplier and change in z', rate, factor, dz)
    assert abs(dz - (d.in_z[j] - d.in_z[j-1])) < 1e-8
    with (HERE / 'burst.csv').open('w', newline='') as f:
        writer = csv.writer(f, lineterminator='\n')
        writer.writerow(vars(d))
        writer.writerows(zip(*(col[start-1:stop+1] for col in vars(d).values())))


if __name__ == '__main__':
    WORK.mkdir(parents=True, exist_ok=True)
    subprocess.run(['cargo', 'build', '--locked', '--release', '--manifest-path',
                    'crates/fall-cli/Cargo.toml', '--target-dir', 'target',
                    '--example', 'uiaa_trace'], cwd=ROOT, check=True)
    with ThreadPoolExecutor(3) as pool:
        list(pool.map(run, CASES))
    compare()
    diagnose()
