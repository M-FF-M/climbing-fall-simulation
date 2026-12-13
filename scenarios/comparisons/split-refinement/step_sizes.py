"""Vary the nominal step on five releases, keeping the 5 µs reference."""
from concurrent.futures import ThreadPoolExecutor
import csv
import json
import subprocess

import numpy as np

from study import EXE, HERE, MODES, WORK, read


def measure(job):
    key, step_us = job
    scene = json.loads((WORK / (key + '.json')).read_bytes())
    # Divide by a million to preserve the same float as the UI's 0.01 ms.
    step = step_us / 1_000_000
    scene['run']['step_s'] = step
    path = WORK / f'{key}-{step_us}us.json'
    path.write_text(json.dumps(scene))
    ref = np.asarray(read(key, 'half')['frames'])[:, 0]
    rows = []
    # Halving a coarse step still leaves 10 µs during the vulnerable part.
    # Also test four subdivisions, with the same trigger and expiry rule.
    modes = ('base', 'watch8', 'cap5') if step_us == 20 else ('base', 'watch8')
    for mode in modes:
        settings = (4, .001, .08, 'follow') if mode == 'cap5' else MODES[mode]
        if mode == 'base' and step_us in (5, 10):
            run = read(key, 'half' if step_us == 5 else 'base')
        else:
            args = [EXE, path, '1.22', *map(str, settings)]
            run = json.loads(subprocess.check_output(args))
            if 'error' in run and step_us == 20:
                # The deliberately coarse stress test can fail before the
                # catch. Keep the error and time instead of a partial RMS.
                rows.append([key, step_us, mode, '', '', '', '', run['error']])
                continue
            if 'error' in run:
                raise RuntimeError(f"{key} {step_us} {mode} {run['error']}")
        if step_us == 10 and mode == 'watch8':
            previous = read(key, mode)
            assert all(previous[k] == run[k] for k in ('frames', 'peak', 'calls', 'events'))
        blocks = run.get('windows', [])
        assert run['calls'] == round(1.22 / step) + (settings[0] - 1) * sum(b - a for a, b in blocks)
        error = np.asarray(run['frames'])[:, 0] - ref
        windows = ' '.join(f'{a*step:.6f}-{b*step:.6f}' for a, b in blocks)
        rows.append([key, step_us, mode, run['calls'], round(np.max(abs(error)), 3),
                     round(np.sqrt(np.mean(error**2)), 3), windows, ''])
    return rows


if __name__ == '__main__':
    keys = ['u11-70-02', 'u12-70-04', 'ift4', 'u11-140-02', 'u12-140-04']
    jobs = [(key, step) for step in (10, 20, 5) for key in keys]
    with ThreadPoolExecutor(4) as pool:
        results = list(pool.map(measure, jobs))
    with (HERE / 'step-sizes.csv').open('w', newline='') as f:
        out = csv.writer(f, lineterminator='\n')
        out.writerow(['id', 'step_us', 'mode', 'calls', 'max_mean_error_N',
                      'rms_mean_error_N', 'refined_intervals_s', 'failure'])
        for pair in results:
            out.writerows(pair)
