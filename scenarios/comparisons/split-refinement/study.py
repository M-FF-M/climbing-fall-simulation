"""Run the H1a matrix against the unmodified Rust world. See README.md."""
from concurrent.futures import ThreadPoolExecutor
import csv
from io import BytesIO
import json
from pathlib import Path
import statistics
import subprocess
import sys
from zipfile import ZipFile

import numpy as np

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
WORK = ROOT / 'target/split-refinement'
PREVIOUS = ROOT / 'target/h1b-previous'
EXAMPLE = 'split_refinement.exe' if sys.platform == 'win32' else 'split_refinement'
EXE = PREVIOUS / 'build/release/examples' / EXAMPLE


def build_previous():
    """Compile the same observer against the pre-refinement core in target/."""
    # Running the H1a experiment on the integrated core would refine twice
    # and overwrite the old uniform reference with an adaptive calculation.
    snapshot = subprocess.check_output([
        'git', 'archive', '--format=zip', '024710887def379a7fa592bf128c40e1a7189cd4',
        'crates/fall-core/src', 'crates/fall-core/examples/platform_fall.rs',
        'crates/fall-core/Cargo.toml', 'crates/fall-cli/src', 'crates/fall-cli/Cargo.toml',
        'crates/fall-cli/Cargo.lock', 'captures/codec/quantities.json'], cwd=ROOT)
    with ZipFile(BytesIO(snapshot)) as archive:
        archive.extractall(PREVIOUS)
    cli = PREVIOUS / 'crates/fall-cli'
    # Keep this copy independent of the enclosing Cargo workspace.
    with (cli / 'Cargo.toml').open('a') as manifest:
        manifest.write('\n[workspace]\n')
    (cli / 'examples').mkdir(exist_ok=True)
    name = 'crates/fall-cli/examples/split_refinement.rs'
    (PREVIOUS / name).write_bytes((ROOT / name).read_bytes())
    subprocess.run(['cargo', 'build', '--locked', '--release', '--manifest-path',
                    cli / 'Cargo.toml', '--target-dir', PREVIOUS / 'build',
                    '--example', 'split_refinement'], cwd=ROOT, check=True)

# Subdivision, duration in seconds, threshold. Fixed windows use newtons.
# For the "follow" trials the threshold is a dimensionless time ratio.
MODES = {
    'base': (1, 0, 0), 'half': (2, 0, 0), 'quarter': (4, 0, 0),
    'local': (2, .001, 0), 'loaded': (2, .001, 1000), 'high': (2, .001, 3000),
    'watch': (2, .001, .04, 'follow'), 'watch8': (2, .001, .08, 'follow'),
    'retained': (2, .100, 1000), 'long': (2, .005, 1000),
    'small': (4, .001, 1000), 'short': (2, .00025, 1000),
}
LONG_CHECK = {'u11-140-02', 'u12-140-04', 'ift4', 'u61793-70-04',
              'u12-70-04', 'u11-70-02', 'u23-70-04', 'u12-45-04'}
FINE_CHECK = LONG_CHECK | {'u3-70-04', 'u4-70-02', 'u12-90-04', 'u11-110-02'}


def modes(key):
    yield from ('base', 'half', 'local', 'loaded', 'high', 'watch', 'watch8')
    if key in FINE_CHECK:
        yield 'quarter'
    if key in LONG_CHECK:
        yield 'retained'
    if key == 'ift4':
        yield from ('short', 'long', 'small')


def read(name, mode):
    return json.loads((WORK / f'{name}_{mode}.out').read_bytes())


def execute(case, mode, timing=False):
    key = case['id']
    args = [EXE, WORK / (key + '.json'), str(case['duration']), *map(str, MODES[mode])]
    if timing:
        args.append('time')
    result = subprocess.check_output(args)
    run = json.loads(result)
    if 'error' in run:
        raise RuntimeError(f"{key} {mode} {run['error']}")
    if not timing:
        (WORK / f'{key}_{mode}.out').write_bytes(result)
    return run


def summarize(cases):
    with (HERE / 'results.csv').open('w', newline='') as f, (HERE / 'splits.csv').open('w', newline='') as events:
        rows = csv.writer(f, lineterminator='\n')
        rows.writerow(['id', 'model', 'damping_Ns', 'segments', 'guides', 'duration_s', 'mode',
                       'splits', 'starts', 'renewals', 'calls', 'intervals', 'max_mean_error_N',
                       'rms_mean_error_N', 'rms_end_error_N', 'peak_end_N', 'peak_end_error_N',
                       'bottom_s', 'mean_1.100s_N'])
        starts = csv.writer(events, lineterminator='\n')
        starts.writerow(['id', 'time_s', 'guide', 'side', 'material_N', 'unloaded_mm', 'ratio', 'activated'])
        for c in cases:
            key = c['id']
            ref = read(key, 'half')
            base = read(key, 'base')
            for mode in modes(key):
                r = read(key, mode)
                samples = np.asarray(r['frames'])
                assert samples.shape == (round(1000 * c['duration']), 3)
                # Compare each case only against its own 5 µs run at the
                # same physical times. All entries use the full time range.
                error = samples[:, :2] - np.asarray(ref['frames'])[:, :2]
                rms = np.sqrt(np.mean(error**2, axis=0))
                activated = sum(e[4] for e in r['events'])
                if mode in ('watch', 'watch8') and not activated:
                    assert r['frames'] == base['frames'] and r['peak'] == base['peak']
                rows.writerow([key, c['model'], c['damping'], c['segments'], c['guides'], c['duration'],
                               mode, len(r['events']), activated, r.get('renewals', 0),
                               r['calls'], r['intervals'], round(np.max(abs(error[:, 0])), 3),
                               *np.round(rms, 3), round(r['peak'], 3), round(r['peak']-ref['peak'], 3),
                               round(r['bottom'], 8) if r['bottom'] else '', round(samples[1099, 0], 3)])
                if mode == 'watch8':
                    for t, side, tension, rest, active, ratio in r['events']:
                        starts.writerow([key, round(t, 8), 1 + side//2, 'out' if side % 2 else 'in',
                                         round(tension, 3), round(rest*1000, 5), round(ratio, 6), int(active)])


def benchmark(cases):
    # No concurrent workers, no sample recording. The baseline does no
    # split detection here. Rotate the order to distribute warm-up effects.
    with (HERE / 'timings.csv').open('w', newline='') as f:
        rows = csv.writer(f, lineterminator='\n')
        rows.writerow(['id', 'round', 'mode', 'seconds', 'calls'])
        for key in ['u11-70-02', 'u12-70-04', 'default-sls']:
            case = next(c for c in cases if c['id'] == key)
            order = ['base', 'watch8', 'half']
            times = {m: [] for m in order}
            for i in range(3):
                for mode in order[i:] + order[:i]:
                    r = execute(case, mode, timing=True)
                    check = read(key, mode)
                    assert r['final_y'] == check['final_y'] and r['calls'] == check['calls']
                    times[mode].append(r['seconds'])
                    rows.writerow([key, i+1, mode, r['seconds'], r['calls']])
                    f.flush()
            print(key, {m: statistics.median(v) for m, v in times.items()}, flush=True)


if __name__ == '__main__':
    subprocess.run(['node', '--preserve-symlinks', '--preserve-symlinks-main',
                    HERE / 'inputs.cjs'], cwd=ROOT, check=True)
    build_previous()
    scenarios = json.loads((WORK / 'cases.json').read_text())
    if '--timing' in sys.argv:
        benchmark(scenarios)
    else:
        jobs = [(case, mode) for case in scenarios for mode in modes(case['id'])]
        with ThreadPoolExecutor(5) as pool:
            list(pool.map(lambda job: execute(*job), jobs))
        summarize(scenarios)
