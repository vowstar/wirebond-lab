"""Read the openEMS matrix fixtures and write comparable low-frequency values."""
import csv
import math
from pathlib import Path
import sys

root = Path(sys.argv[1])


def read(case):
    with (root / case / "result.csv").open() as f:
        return [list(map(float, row)) for row in csv.reader(f)]


def arc(first, second):
    for a, b in zip(read(first), read(second), strict=True):
        f = a[0]
        assert f == b[0]
        s11, s21 = complex(*a[1:3]), complex(*a[3:5])
        s22, s12 = complex(*b[1:3]), complex(*b[3:5])
        assert abs(s12 - s21) < 0.001
        series = 50 * ((1+s11)*(1+s22)-s12*s21) / (2*s21)
        shunt = ((1-s11)*(1-s22)-s12*s21) / (100*s21)
        yield f, series.imag * 1e9/(math.tau*f), shunt.imag * 1e15/(math.tau*f)


print("fixture,freq_GHz,L_nH,C_fF,delta_L_nH,delta_C_fF")
for name, base, changed in [
    ("length5", "g1", read("g2")),
    ("length4", "h1", read("h2")),
    ("rise_line", "g1", arc("arc1", "arc2")),
    ("rise_round", "round0", arc("round1", "round2")),
]:
    for row, initial in zip(changed, read(base), strict=True):
        f, inductance, cap = row[:3]
        assert f == initial[0]
        print(f"{name},{f/1e9:g},{inductance:.6f},{cap:.6f},"
              f"{inductance-initial[1]:.6f},{cap-initial[2]:.6f}")
