# Bring a measurement to the lab

[Research index](README.md) · [Workbench plan](WORKBENCH.md) · [Source](../../crates/fart-services/src/bench_stats.rs)

Use `fart bench stats` on a numeric column in a local flat CSV. The command reads standard input without a network, GPU, Python installation or game engine. Start with a desktop CSV export or a file from a data archive.

```sh
fart bench stats gauge_pa < vent.csv
fart bench stats 'p (mbar)' < jena_climate_2009_2016.csv
```

The output gives the file's SHA-256 and byte count, column name, observation count, minimum, maximum, arithmetic mean and sample standard deviation. The values retain the input units. No conversion or quality screening is inferred from the name. One row has no sample standard deviation, reported as JSON null.

The implementation centers on the first value and updates the mean and sum of squared deviations in one pass with binary64 arithmetic. It retains one bounded line at a time. The denominator for the variance is $n-1$. Each row has equal weight. For irregular solver samples the result describes sampled values. A time average would require integration with the actual timestamps. The standard deviation does not estimate the uncertainty of a mean from correlated measurements.

## Reproduce an external dataset check

The [Jena climate CSV on Hugging Face](https://huggingface.co/datasets/sayanroy058/Jena-Climate/blob/82109ae0afc5851dd47d0874403ba4b1a7abbe2b/jena_climate_2009_2016.csv) is a third-party mirror. Review source rights before reuse. Download the raw file at the pinned revision, keep it outside the repository and compare its digest before interpreting results. The data are not redistributed here.

| Check | Expected for this exact file |
| --- | --- |
| Bytes | 43,164,220 |
| SHA-256 | `9626d3964f7afb3fa94b6f3d3a0e92fe96e4a4477c31ed9875cc64d6717c129f` |
| Column | `p (mbar)` |
| Rows | 420,551 |
| Range | 913.60 to 1015.35 mbar |
| Mean | 989.2127760961 mbar |
| Sample standard deviation | 8.3584806966 mbar |

Compare rounded summaries to within $10^{-8}$ mbar for this regression. The following independent check trades memory for a different summation method.

```python
import csv, math, statistics
with open("jena_climate_2009_2016.csv", newline="", encoding="utf-8") as stream:
    values = [float(row["p (mbar)"]) for row in csv.DictReader(stream)]
print(len(values), min(values), max(values))
print(math.fsum(values) / len(values), statistics.stdev(values))
```

A station pressure is an environmental observation. The vent model expects excess pressure above a specified ambient pressure. Never substitute one directly for the other.

## Data contract and limits

- Use UTF-8 with a single header line, commas and fixed row width. Fields may have one pair of surrounding quotes. Embedded quotes, commas within a quoted cell, control characters and multiline fields are unsupported. The requested name must occur exactly once.
- The current command stops above 1 GiB total or 64 KiB per line, including terminators. It rejects missing, nonnumeric and nonfinite selected values and detected numerical overflow. Numeric sentinel codes still count as numbers. Apply documented quality masks first and keep their provenance.
- Only local bytes enter this command. It does not download datasets, import remote code or deserialize models. Archive the original file, selected column, quality decisions and app revision with results. A matching hash checks identity, not calibration.

## Which formats come next?

[NVIDIA's PhysicsNeMo Darcy example](https://docs.nvidia.com/physicsnemo/25.08/physicsnemo-sym/user_guide/neural_operators/darcy_fno.html) uses HDF5 fields. A useful first comparison would pair permeability inputs with pressure outputs on the same grid. Preserve sample identity, coordinates, units, normalization, boundary conditions and the train/test split. Require a small analytical reference, a held-out comparison, mass balance and mesh refinement before interpreting solver agreement. A column summary cannot establish any of these.

Treat multidimensional HDF5 and partitioned Parquet as separate proposed adapters. Validate rank, dimension products, decoded size, resource limits, chunk selection and unsupported codecs before materialization. Test corrupt inputs and deny external references. Run the same reference reduction with different chunk sizes. Keep provider credentials and dataset execution outside the analysis engine.

## What research teams can teach this project

| Public example | Design implication | Test here |
| --- | --- | --- |
| [CERN ROOT RDataFrame](https://root.cern/manual/data_frame/) schedules multiple pending actions together. | Share data scans across related statistics. | Compare byte counts, memory and numerical results with a small independent calculation. |
| [NASA Trick](https://github.com/nasa/trick) supplies reusable simulation infrastructure. [Open MCT](https://software.nasa.gov/software/ARC-15256-1D) provides a configurable visualization framework. | Separate the model, retained record and instrument client. | Recover an experiment with the CLI while the desktop is unavailable. |
| [SpaceX's public simulation engineering role](https://job-boards.greenhouse.io/spacex/jobs/8829320002) emphasizes prototyping, quantifying constraints, reliability and user feedback. | Define the user's workflow and failure budget before optimizing. | Test cancellation and recovery with real users and publish the timings and failure cases. |

These are design references. No institutional adoption, certification or flight qualification is claimed.
