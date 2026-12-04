"""Compare the two fitted series models with the unmodified native Rust rig."""
import sys

import numpy as np

from fit_drop import ROOT, REPORT, fits, write_rows
from materials import G, integrate

sys.path.insert(0, str(ROOT / "docs/physics/plots"))
from drop_rig import rust_drop


def main():
    rows = []
    length = 2.60  # The existing native harness has fixed geometry.
    speed = np.sqrt(2*G*(2.30+length-.30))
    t = np.arange(1651)/1000
    for name in ("linear", "power"):
        m = fits()[name]
        reference = integrate(m, t, length, speed)
        material = (1000*m.k, m.p, 1000*m.k2, 1000*m.k2*m.ratio, m.tau, m.b)
        errors = []
        for step in (100, 50):
            samples = rust_drop(step, 1650, material)[::1000//step]
            np.testing.assert_allclose(samples["time_s"], t, rtol=0, atol=1e-12)
            df = max(abs(samples["tension_n"]-1000*reference.force))
            dh = max(abs(samples["height_m"]-(.30-length-length*reference.strain)))
            errors.append((df, dh))
            rows.append(dict(name=name,step_us=step,max_force_error_N=df,max_height_error_mm=1000*dh))
        assert np.all(np.array(errors[1]) < .65*np.array(errors[0]))
        assert errors[1][0] < 15 and errors[1][1] < .002
    write_rows(REPORT / "rust-check.csv", rows)


if __name__ == "__main__":
    main()
