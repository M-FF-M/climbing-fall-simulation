"""Check when refinement ends and whether it returns after the first catch."""
from concurrent.futures import ThreadPoolExecutor
import csv
import json
import subprocess

from study import EXE, HERE, MODES, WORK, read


def follow(key):
    args = [EXE, WORK / (key + '.json'), '4', *map(str, MODES['watch8'])]
    run = json.loads(subprocess.check_output(args))
    if 'error' in run:
        return [key, '', '', '', '', '', '', run['error']]
    prefix = read(key, 'watch8')['frames']
    assert len(run['frames']) == 4000 and run['frames'][:len(prefix)] == prefix
    windows = run['windows']
    assert run['calls'] == 400000 + sum(b - a for a, b in windows)
    blocks = ' '.join(f'{a/100000:.5f}-{b/100000:.5f}' for a, b in windows)
    return [key, len(run['events']), sum(e[4] for e in run['events']),
            round(max(e[5] for e in run['events']), 6), round(run['bottom'], 6),
            run['calls'], blocks, '']


if __name__ == '__main__':
    keys = ['u11-70-02', 'u12-70-04', 'u11-140-02', 'u12-140-04',
            'default-power', 'slings-power', 'no-friction-power', 'no-friction-sls']
    with ThreadPoolExecutor(4) as pool, (HERE / 'four-seconds.csv').open('w', newline='') as f:
        out = csv.writer(f, lineterminator='\n')
        out.writerow(['id', 'splits', 'starts', 'max_split_ratio', 'bottom_s',
                      'calls', 'refined_intervals_s', 'failure'])
        for row in pool.map(follow, keys):
            out.writerow(row)
            f.flush()
