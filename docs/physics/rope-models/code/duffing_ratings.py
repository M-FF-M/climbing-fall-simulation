"""Check the range of ratings attainable by the shortening-damped Duffing spring."""

import csv

import numpy as np
from scipy.optimize import brentq

from catalogue_study import L, V0, catalogue, duffing_ratings
from fit_drop import MEASUREMENTS, REPORT, SPECIMENS, write_rows
from materials import MASS, WEIGHT, Material, duffing_at_static
from measurement import read_csv_columns


def least_dynamic_at_peak(peak):
    """Sharp lower bound for this rig and these peak forces. See Appendix E.2."""
    q = WEIGHT/peak
    a = .5*MASS*V0**2/(1000*peak*L)
    b = .5-q
    # f is the cubic force fraction at the bottom and y = strain80 / strainBottom.
    # y-q = f*y*(1-y²) and y <= q^(1/3). The maximum of y*(1-y²)
    # on this interval is attained here. The inequality certifies d(f) >= d(0).
    y = min(np.cbrt(q), 1/np.sqrt(3))
    if b <= .25 or (a+b)*y*(1-y*y) > (1-q)/4:
        raise ValueError("The linear-minimum proof does not cover this rig and peak")
    bottom = a/b
    minimum = bottom*(1-q)/(1+q*bottom)
    np.testing.assert_allclose(duffing_ratings(Material("duffing", peak/bottom, 0.)),
                               [peak, minimum], rtol=1e-10)
    return minimum


def exact_static_solutions(target):
    # Trace the entire cubic share at 80 kg, including the pure limits. Refine
    # every crossing of each rating. Both endpoints can miss an interior root.
    grid = np.linspace(0., 1., 1001)

    def ratings(share):
        return duffing_ratings(duffing_at_static(target.static, share, 1.))

    values = np.array([ratings(q) for q in grid])
    targets = np.array([target.peak, target.dynamic])
    answers = []
    for i, wanted in enumerate(targets):
        intervals = np.where(np.diff(np.sign(values[:, i]-wanted)))[0]
        roots = [brentq(lambda q: ratings(q)[i]-wanted, grid[j], grid[j+1]) for j in intervals]
        answers.append(min((ratings(q) for q in roots), key=lambda r: abs(r[1-i]-targets[1-i])))

    return answers


def main():
    rows = []
    # Read the actual rating fits shown in Appendix D.
    with (REPORT/"catalogue-fits.csv").open(newline="", encoding="utf-8") as file:
        predictions = {int(row["drop"]): row for row in csv.DictReader(file) if row["name"] == "duffing"}
    for number in SPECIMENS:
        path, = MEASUREMENTS.glob(f"{number}_Report_*.csv")
        target = catalogue(path)
        minimum = least_dynamic_at_peak(target.peak)
        assert minimum > target.dynamic
        raw_peak = read_csv_columns(path)["max_force_unfiltered_kn"]
        raw_minimum = least_dynamic_at_peak(raw_peak)
        exact_p, exact_d = exact_static_solutions(target)
        predicted = predictions[number]
        # Re-evaluate the independent bound at the fitted peak. The catalogue
        # search selected the pure linear limit on every specimen.
        np.testing.assert_allclose(float(predicted["dynamic_pct"]),
                                   100*least_dynamic_at_peak(float(predicted["peak_kN"])), atol=1e-5)
        rows.append(dict(drop=number, rated_peak_kN=target.peak, rated_dynamic_pct=100*target.dynamic,
                         rated_static_pct=100*target.static, minimum_at_peak_pct=100*minimum,
                         raw_header_peak_kN=raw_peak, minimum_at_raw_peak_pct=100*raw_minimum,
                         exact_static_peak_dynamic_pct=100*exact_p[1],
                         exact_static_dynamic_peak_kN=exact_d[0], compromise_peak_kN=predicted["peak_kN"],
                         compromise_dynamic_pct=predicted["dynamic_pct"], compromise_static_pct=predicted["static_pct"]))
    write_rows(REPORT/"duffing-ratings.csv", rows)


if __name__ == "__main__":
    main()
