# Patches kept for reference

- `pack-held-conds.patch`: packs the parsed conditions held during a load. Saves about 5.5 MB
  of peak memory loading BW-RL (5,131 rules) but makes loading about 15% slower. Not applied
  (John's choice, 2026-12-11).
- `windows-pyo3-importlib.patch`: the change that let the Python module be cross-built for
  Windows (pyo3 generate-import-lib). Already in the code since release 0.0.3.
