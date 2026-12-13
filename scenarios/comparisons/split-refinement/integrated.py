"""H1b. Exercise the solver's own clock with the 38 H1a releases."""
from concurrent.futures import ThreadPoolExecutor
import csv
import gzip
import json
import subprocess
import sys

import numpy as np

from study import EXAMPLE, EXE as PREVIOUS_EXE, HERE, ROOT, WORK, build_previous, read

EXE = ROOT / 'target/release/examples' / EXAMPLE
EXAMPLES = ['u11-70-02', 'u12-70-04']
STRESS = EXAMPLES + ['ift4', 'u11-140-02', 'u12-140-04']


def freeze(cases):
    """Archive just the channels needed here, from the original H1a study."""
    columns = {c['id']: np.asarray(read(c['id'], 'half')['frames'])[:, 0] for c in cases}
    for key in EXAMPLES:
        columns[key + '_original'] = np.asarray(read(key, 'base')['frames'])[:, 0]
    with gzip.GzipFile(HERE / 'reference.csv.gz', 'wb', mtime=0) as f:
        f.write(('ms,' + ','.join(columns) + '\n').encode())
        for i in range(max(map(len, columns.values()))):
            values = [f'{v[i]:.6f}' if i < len(v) else '' for v in columns.values()]
            f.write((str(i + 1) + ',' + ','.join(values) + '\n').encode())


def simulate(job):
    case, us = job
    key = case['id']
    scene = json.loads((WORK / (key + '.json')).read_bytes())
    scene['run']['step_s'] = us / 1_000_000
    source = WORK / f'{key}-{us}us.json'
    source.write_text(json.dumps(scene))
    # Exactly one public step per nominal tick. No external subdivision.
    output = subprocess.check_output([EXE, source, str(case['duration']), '1', '0', '0'])
    run = json.loads(output)
    if 'error' in run:
        raise RuntimeError(f"{key} at {us} microseconds: {run['error']}")
    (WORK / f'{key}-{us}us-core.out').write_bytes(output)
    print(key, us, run['calls'], run['intervals'], flush=True)


def summarize(jobs):
    ref = np.genfromtxt(HERE / 'reference.csv.gz', delimiter=',', skip_header=1)
    with gzip.open(HERE / 'reference.csv.gz', 'rt') as f:
        columns = f.readline().strip().split(',')
    with (HERE / 'integrated.csv').open('w', newline='') as summary, (HERE / 'catch.csv').open('w', newline='') as history:
        out = csv.writer(summary, lineterminator='\n')
        force = csv.writer(history, lineterminator='\n')
        out.writerow(['id', 'step_us', 'calls', 'intervals', 'max_mean_error_N',
                      'rms_mean_error_N', 'mean_1.100s_N', 'refined_intervals_s'])
        force.writerow(['id', 'ms', 'original_N', 'integrated_N', 'reference_N'])
        for case, us in jobs:
            key = case['id']
            run = json.loads((WORK / f'{key}-{us}us-core.out').read_bytes())
            y = np.asarray(run['frames'])[:, 0]
            assert len(y) == round(1000 * case['duration'])
            assert run['calls'] == round(1_000_000 * case['duration'] / us)
            reference = ref[:len(y), columns.index(key)]
            error = y - reference
            # A large numerical dip was several kN. Keep a margin above
            # the observed 220 N worst case for floating-point differences.
            assert np.max(abs(error)) < 300, (key, us, np.max(abs(error)))
            if case['guides'] > 1:
                assert run['intervals'] == run['calls'], key
            blocks = ' '.join(f'{a*us/1e6:.6f}-{b*us/1e6:.6f}' for a, b in run['windows'])
            out.writerow([key, us, run['calls'], run['intervals'], round(np.max(abs(error)), 3),
                          round(np.sqrt(np.mean(error**2)), 3), round(y[1099], 3), blocks])
            if key in EXAMPLES and us == 10:
                old = ref[:, columns.index(key + '_original')]
                for i in range(999, 1200):
                    force.writerow([key, i+1, round(old[i], 3), round(y[i], 3), round(reference[i], 3)])


def check_later_catches(key):
    """Check that the solver restores its normal clock and can reactivate."""
    output = subprocess.check_output([EXE, WORK / (key + '.json'), '4', '1', '0', '0'])
    run = json.loads(output)
    if 'error' in run:
        raise RuntimeError(f"{key} over four seconds: {run['error']}")
    prefix = json.loads((WORK / f'{key}-10us-core.out').read_bytes())['frames']
    assert run['frames'][:len(prefix)] == prefix
    assert run['calls'] == 400000
    blocks = ' '.join(f'{a/1e5:.5f}-{b/1e5:.5f}' for a, b in run['windows'])
    with (HERE / 'four-seconds.csv').open() as f:
        previous = next(row for row in csv.DictReader(f) if row['id'] == key)
    print(key, run['intervals'], blocks, flush=True)
    assert blocks == previous['refined_intervals_s'], (key, previous['refined_intervals_s'], blocks)
    assert run['intervals'] == int(previous['calls'])


def benchmark(previous):
    """Compare nominal calls in the two release builds, without recording."""
    with (HERE / 'integrated-timings.csv').open('w', newline='') as f:
        out = csv.writer(f, lineterminator='\n')
        out.writerow(['id', 'round', 'solver', 'seconds', 'intervals'])
        for key in EXAMPLES + ['default-sls']:
            duration = '1.4' if key == 'default-sls' else '1.22'
            order = [('original', previous), ('integrated', EXE)]
            for i in range(3):
                for label, exe in order:
                    args = [exe, WORK / (key + '.json'), duration, '1', '0', '0', 'time']
                    run = json.loads(subprocess.check_output(args))
                    assert run['calls'] == round(float(duration) * 100000)
                    if label == 'integrated':
                        recorded = json.loads((WORK / f'{key}-10us-core.out').read_bytes())
                        assert run['final_y'] == recorded['final_y']
                    else:
                        assert run['intervals'] == run['calls']
                    out.writerow([key, i+1, label, round(run['seconds'], 5), run['intervals']])
                    f.flush()
                order.reverse()
            print(key, 'timed', flush=True)


if __name__ == '__main__':
    subprocess.run(['node', '--preserve-symlinks', '--preserve-symlinks-main',
                    HERE / 'inputs.cjs'], cwd=ROOT, check=True)
    cases = json.loads((WORK / 'cases.json').read_text())
    if '--freeze' in sys.argv:
        freeze(cases)
        sys.exit()
    jobs = [(c, 10) for c in cases] + [(c, u) for c in cases if c['id'] in STRESS for u in (5, 20)]
    if '--summarize' not in sys.argv:
        subprocess.run(['cargo', 'build', '--locked', '--release', '--manifest-path',
                        'crates/fall-cli/Cargo.toml', '--target-dir', 'target',
                        '--example', 'split_refinement'], cwd=ROOT, check=True)
        if '--timing' in sys.argv:
            build_previous()
            benchmark(PREVIOUS_EXE)
            sys.exit()
        with ThreadPoolExecutor(4) as pool:
            if '--long' in sys.argv:
                list(pool.map(check_later_catches, EXAMPLES + ['u11-140-02', 'u12-140-04']))
                sys.exit()
            list(pool.map(simulate, jobs))
    summarize(jobs)
