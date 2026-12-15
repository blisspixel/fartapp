//! Wave 7 bounded-memory parallel streaming reduction engine:
//! - Chan-Golub-LeVeque mergeable grouped statistics (`count`, `mean`, `M2`,
//!   Neumaier-compensated `sum`, exact `min`/`max` with source row indices).
//! - Halo-aware rare peak detection that never misses events straddling
//!   partition boundaries.
//! - Extrema-preserving M4 / min-max plot tiles retaining exact source row
//!   indices for raw-row drilldown.
//! - Mergeable streaming multi-harmonic normal equations.
//!
//! Pure Rust (`#![forbid(unsafe_code)]`, zero external crates).

use std::collections::BTreeMap;

use crate::timeseries::HarmonicNormalAccumulator;

/// Maximum plot tiles retained per streaming query.
pub const MAX_PLOT_TILES: usize = 2_048;
/// Maximum rare peaks retained per streaming query.
pub const MAX_RETAINED_PEAKS: usize = 256;

/// One streaming observation row entering a partition reducer.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StreamRow {
    /// Zero-based global logical row index in the source dataset.
    pub row_index: u64,
    /// Group identifier (e.g. sensor channel or bin ID).
    pub group_id: u32,
    /// Timestamp in declared time units.
    pub time: f64,
    /// Raw value before explicit affine unit conversion.
    pub raw_value: f64,
    /// Sensor quality flag (`0` = valid, non-zero = flagged).
    pub quality_flag: i32,
}

/// Configuration for one unified streaming workload.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StreamConfig {
    /// Explicit affine scale converting raw units to target units (`v' = v*scale + offset`).
    pub unit_scale: f64,
    /// Explicit affine offset converting raw units to target units.
    pub unit_offset: f64,
    /// Rare peak threshold in target units (a local maximum strictly above this is recorded).
    pub peak_threshold: f64,
    /// Fundamental period `P > 0` for streaming harmonic normal equations.
    pub harmonic_period: f64,
    /// Number of harmonic orders `1..=6`.
    pub harmonics: usize,
    /// Start of the plot tile time window.
    pub tile_t_start: f64,
    /// End of the plot tile time window (`> tile_t_start`).
    pub tile_t_end: f64,
    /// Number of extrema-preserving M4 plot tiles (`1..=2048`).
    pub tile_count: usize,
}

impl StreamConfig {
    /// Validate explicit streaming workload bounds.
    pub fn validate(&self) -> Result<(), &'static str> {
        if !self.unit_scale.is_finite() || self.unit_scale == 0.0 || !self.unit_offset.is_finite() {
            return Err("invalid_unit_conversion");
        }
        if !self.peak_threshold.is_finite() {
            return Err("invalid_peak_threshold");
        }
        if !self.harmonic_period.is_finite() || self.harmonic_period <= 0.0 {
            return Err("invalid_harmonic_period");
        }
        if self.harmonics == 0 || self.harmonics > 6 {
            return Err("invalid_harmonic_order");
        }
        if !self.tile_t_start.is_finite()
            || !self.tile_t_end.is_finite()
            || self.tile_t_end <= self.tile_t_start
            || !(self.tile_t_end - self.tile_t_start).is_finite()
        {
            return Err("invalid_tile_time_range");
        }
        if self.tile_count == 0 || self.tile_count > MAX_PLOT_TILES {
            return Err("invalid_tile_count");
        }
        Ok(())
    }
}

/// Chan-Golub-LeVeque mergeable streaming statistics with Neumaier summation
/// and exact source row provenance for extrema.
#[derive(Debug, Clone, PartialEq)]
pub struct GroupStats {
    /// Count of accepted observations.
    pub count: u64,
    /// Running mean in target units.
    pub mean: f64,
    /// Running sum of squared deviations from the mean (`M2`).
    pub m2: f64,
    /// Neumaier-compensated sum.
    pub sum: f64,
    /// Neumaier compensation term.
    pub sum_comp: f64,
    /// Exact minimum observed value.
    pub min_value: f64,
    /// Global source row index where `min_value` occurred.
    pub min_row: u64,
    /// Exact maximum observed value.
    pub max_value: f64,
    /// Global source row index where `max_value` occurred.
    pub max_row: u64,
}

impl Default for GroupStats {
    fn default() -> Self {
        Self {
            count: 0,
            mean: 0.0,
            m2: 0.0,
            sum: 0.0,
            sum_comp: 0.0,
            min_value: f64::INFINITY,
            min_row: 0,
            max_value: f64::NEG_INFINITY,
            max_row: 0,
        }
    }
}

impl GroupStats {
    /// Update with one finite observation `(row_index, value)`.
    pub fn push(&mut self, row_index: u64, value: f64) {
        // Neumaier compensated sum
        let t = self.sum + value;
        if self.sum.abs() >= value.abs() {
            self.sum_comp += (self.sum - t) + value;
        } else {
            self.sum_comp += (value - t) + self.sum;
        }
        self.sum = t;

        if self.count == 0 {
            self.count = 1;
            self.mean = value;
            self.m2 = 0.0;
            self.min_value = value;
            self.min_row = row_index;
            self.max_value = value;
            self.max_row = row_index;
            return;
        }
        self.count += 1;
        let delta = value - self.mean;
        self.mean += delta / (self.count as f64);
        let delta2 = value - self.mean;
        self.m2 += delta * delta2;
        if value < self.min_value || (value == self.min_value && row_index < self.min_row) {
            self.min_value = value;
            self.min_row = row_index;
        }
        if value > self.max_value || (value == self.max_value && row_index < self.max_row) {
            self.max_value = value;
            self.max_row = row_index;
        }
    }

    /// Merge another `GroupStats` into `self` using exact Chan-Golub-LeVeque update.
    pub fn merge(&mut self, other: &Self) {
        if other.count == 0 {
            return;
        }
        if self.count == 0 {
            *self = other.clone();
            return;
        }
        let na = self.count as f64;
        let nb = other.count as f64;
        let total = self.count.saturating_add(other.count);
        let delta = other.mean - self.mean;
        let n_tot = na + nb;
        self.mean += delta * (nb / n_tot);
        self.m2 += other.m2 + delta * delta * (na * nb / n_tot);
        self.count = total;

        // Combine Neumaier compensated sums without collapsing `other.sum_comp` into `other.sum`.
        let t = self.sum + other.sum;
        if self.sum.abs() >= other.sum.abs() {
            self.sum_comp += (self.sum - t) + other.sum;
        } else {
            self.sum_comp += (other.sum - t) + self.sum;
        }
        self.sum = t;
        self.sum_comp += other.sum_comp;

        if other.min_value < self.min_value
            || (other.min_value == self.min_value && other.min_row < self.min_row)
        {
            self.min_value = other.min_value;
            self.min_row = other.min_row;
        }
        if other.max_value > self.max_value
            || (other.max_value == self.max_value && other.max_row < self.max_row)
        {
            self.max_value = other.max_value;
            self.max_row = other.max_row;
        }
    }

    /// Compensated total sum.
    pub fn total_sum(&self) -> f64 {
        self.sum + self.sum_comp
    }

    /// Unbiased sample standard deviation (`n - 1` denominator); `None` if `count < 2`.
    pub fn sample_std(&self) -> Option<f64> {
        if self.count < 2 {
            None
        } else {
            Some((self.m2 / ((self.count - 1) as f64)).max(0.0).sqrt())
        }
    }
}

/// One detected rare peak with exact global source row provenance.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DetectedPeak {
    /// Global source row index of the peak.
    pub row_index: u64,
    /// Group ID of the peak sample.
    pub group_id: u32,
    /// Timestamp of the peak.
    pub time: f64,
    /// Converted target value at the peak.
    pub value: f64,
    /// True if detected across a partition boundary seam.
    pub at_partition_seam: bool,
}

/// One extrema-preserving M4 plot tile retaining first, min, max, and last
/// observations with exact global source row indices.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlotTile {
    /// Zero-based tile index.
    pub tile_index: usize,
    /// Number of valid observations falling in this tile.
    pub count: u64,
    /// Earliest row index in tile.
    pub first_row: u64,
    /// Value at `first_row`.
    pub first_value: f64,
    /// Row index of exact minimum in tile.
    pub min_row: u64,
    /// Exact minimum value in tile.
    pub min_value: f64,
    /// Row index of exact maximum in tile.
    pub max_row: u64,
    /// Exact maximum value in tile.
    pub max_value: f64,
    /// Latest row index in tile.
    pub last_row: u64,
    /// Value at `last_row`.
    pub last_value: f64,
}

impl PlotTile {
    /// Construct an empty plot tile.
    pub fn empty(tile_index: usize) -> Self {
        Self {
            tile_index,
            count: 0,
            first_row: u64::MAX,
            first_value: 0.0,
            min_row: u64::MAX,
            min_value: f64::INFINITY,
            max_row: u64::MAX,
            max_value: f64::NEG_INFINITY,
            last_row: 0,
            last_value: 0.0,
        }
    }

    /// Push one observation into this tile.
    pub fn push(&mut self, row_index: u64, value: f64) {
        if self.count == 0 {
            self.count = 1;
            self.first_row = row_index;
            self.first_value = value;
            self.min_row = row_index;
            self.min_value = value;
            self.max_row = row_index;
            self.max_value = value;
            self.last_row = row_index;
            self.last_value = value;
            return;
        }
        self.count += 1;
        if row_index < self.first_row {
            self.first_row = row_index;
            self.first_value = value;
        }
        if row_index > self.last_row {
            self.last_row = row_index;
            self.last_value = value;
        }
        if value < self.min_value || (value == self.min_value && row_index < self.min_row) {
            self.min_value = value;
            self.min_row = row_index;
        }
        if value > self.max_value || (value == self.max_value && row_index < self.max_row) {
            self.max_value = value;
            self.max_row = row_index;
        }
    }

    /// Merge another tile covering the same `tile_index` into `self`.
    pub fn merge(&mut self, other: &Self) {
        if other.count == 0 {
            return;
        }
        if self.count == 0 {
            *self = *other;
            return;
        }
        self.count = self.count.saturating_add(other.count);
        if other.first_row < self.first_row {
            self.first_row = other.first_row;
            self.first_value = other.first_value;
        }
        if other.last_row > self.last_row {
            self.last_row = other.last_row;
            self.last_value = other.last_value;
        }
        if other.min_value < self.min_value
            || (other.min_value == self.min_value && other.min_row < self.min_row)
        {
            self.min_value = other.min_value;
            self.min_row = other.min_row;
        }
        if other.max_value > self.max_value
            || (other.max_value == self.max_value && other.max_row < self.max_row)
        {
            self.max_value = other.max_value;
            self.max_row = other.max_row;
        }
    }
}

/// Boundary sample retained at the start/end of a logical partition for seam peak checks.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BoundarySample {
    /// Global source row index.
    pub row_index: u64,
    /// Group ID.
    pub group_id: u32,
    /// Timestamp.
    pub time: f64,
    /// Converted target value.
    pub value: f64,
}

/// Partial reduction produced by scanning one logical partition.
#[derive(Debug, Clone, PartialEq)]
pub struct PartitionReduction {
    /// Logical partition ID (`0..num_partitions`).
    pub partition_id: usize,
    /// Total rows scanned in this partition.
    pub rows_scanned: u64,
    /// Accepted quality-passing rows.
    pub accepted_rows: u64,
    /// Quality-flagged rows filtered out.
    pub flagged_rows: u64,
    /// Corrupt/non-finite rows rejected.
    pub rejected_rows: u64,
    /// Global merged statistics for this partition.
    pub global: GroupStats,
    /// Per-group statistics.
    pub groups: BTreeMap<u32, GroupStats>,
    /// Peaks strictly interior to this partition (or checked against provided halos).
    pub peaks: Vec<DetectedPeak>,
    /// First two accepted samples of this partition (for seam peak reconciliation).
    pub head_samples: Vec<BoundarySample>,
    /// Last two accepted samples of this partition (for seam peak reconciliation).
    pub tail_samples: Vec<BoundarySample>,
    /// Extrema-preserving M4 plot tiles.
    pub tiles: Vec<PlotTile>,
    /// Streaming harmonic normal equations for this partition.
    pub harmonic: HarmonicNormalAccumulator,
}

/// Scan one logical partition from an iterator in strictly bounded `O(groups + tiles + peaks)`
/// memory (zero whole-partition `Vec<StreamRow>` materialization).
pub fn reduce_partition_iter<I: IntoIterator<Item = StreamRow>>(
    partition_id: usize,
    rows: I,
    cfg: StreamConfig,
    left_halo: Option<BoundarySample>,
    right_halo: Option<BoundarySample>,
) -> Result<PartitionReduction, &'static str> {
    cfg.validate()?;
    let mut global = GroupStats::default();
    let mut groups: BTreeMap<u32, GroupStats> = BTreeMap::new();
    let mut tiles: Vec<PlotTile> = (0..cfg.tile_count).map(PlotTile::empty).collect();
    let mut harmonic = HarmonicNormalAccumulator::new(
        cfg.harmonic_period,
        cfg.harmonics,
        false,
        cfg.tile_t_start,
    )?;

    let mut rows_scanned = 0u64;
    let mut accepted_rows = 0u64;
    let mut flagged_rows = 0u64;
    let mut rejected_rows = 0u64;
    let mut peaks: Vec<DetectedPeak> = Vec::new();
    let mut head_samples: Vec<BoundarySample> = Vec::with_capacity(2);
    let mut tail_samples: Vec<BoundarySample> = Vec::with_capacity(2);

    // Three-point sliding window `[prev2, prev1, cur]` for local-maximum detection.
    let mut prev2: Option<BoundarySample> = left_halo;
    let mut prev1: Option<BoundarySample> = None;

    let tile_span = cfg.tile_t_end - cfg.tile_t_start;

    for r in rows {
        rows_scanned += 1;
        if r.quality_flag != 0 {
            flagged_rows += 1;
            continue;
        }
        if !r.time.is_finite() || !r.raw_value.is_finite() {
            rejected_rows += 1;
            continue;
        }
        let val = r.raw_value * cfg.unit_scale + cfg.unit_offset;
        if !val.is_finite() {
            rejected_rows += 1;
            continue;
        }
        accepted_rows += 1;
        global.push(r.row_index, val);
        groups.entry(r.group_id).or_default().push(r.row_index, val);
        harmonic.push(r.time, val, 1.0)?;

        // Map to M4 plot tile
        if r.time >= cfg.tile_t_start && r.time <= cfg.tile_t_end {
            let frac = ((r.time - cfg.tile_t_start) / tile_span).clamp(0.0, 1.0);
            let idx = ((frac * (cfg.tile_count as f64)).floor() as usize).min(cfg.tile_count - 1);
            tiles[idx].push(r.row_index, val);
        }

        let cur = BoundarySample {
            row_index: r.row_index,
            group_id: r.group_id,
            time: r.time,
            value: val,
        };
        if head_samples.len() < 2 {
            head_samples.push(cur);
        }
        if tail_samples.len() == 2 {
            tail_samples.remove(0);
        }
        tail_samples.push(cur);

        if let (Some(a), Some(b)) = (prev2, prev1)
            && b.value > cfg.peak_threshold
            && b.value >= a.value
            && b.value > cur.value
            && peaks.len() < MAX_RETAINED_PEAKS
        {
            let seam = left_halo.is_some_and(|h| h.row_index == a.row_index);
            peaks.push(DetectedPeak {
                row_index: b.row_index,
                group_id: b.group_id,
                time: b.time,
                value: b.value,
                at_partition_seam: seam,
            });
        }
        prev2 = prev1.or(prev2);
        prev1 = Some(cur);
    }

    // Check last sample of partition against `right_halo` if supplied.
    if let (Some(a), Some(b), Some(c)) = (prev2, prev1, right_halo)
        && b.value > cfg.peak_threshold
        && b.value >= a.value
        && b.value > c.value
        && peaks.len() < MAX_RETAINED_PEAKS
    {
        peaks.push(DetectedPeak {
            row_index: b.row_index,
            group_id: b.group_id,
            time: b.time,
            value: b.value,
            at_partition_seam: true,
        });
    }

    Ok(PartitionReduction {
        partition_id,
        rows_scanned,
        accepted_rows,
        flagged_rows,
        rejected_rows,
        global,
        groups,
        peaks,
        head_samples,
        tail_samples,
        tiles,
        harmonic,
    })
}

/// Scan one logical partition slice, producing a mergeable `PartitionReduction`.
pub fn reduce_partition(
    partition_id: usize,
    rows: &[StreamRow],
    cfg: StreamConfig,
    left_halo: Option<BoundarySample>,
    right_halo: Option<BoundarySample>,
) -> Result<PartitionReduction, &'static str> {
    reduce_partition_iter(
        partition_id,
        rows.iter().copied(),
        cfg,
        left_halo,
        right_halo,
    )
}

/// Merged output across an arbitrary set of ordered logical partitions.
#[derive(Debug, Clone, PartialEq)]
pub struct MergedStreamResult {
    /// Total rows scanned across all partitions.
    pub rows_scanned: u64,
    /// Total accepted rows.
    pub accepted_rows: u64,
    /// Total quality-flagged rows.
    pub flagged_rows: u64,
    /// Total corrupt/non-finite rejected rows.
    pub rejected_rows: u64,
    /// Global merged statistics.
    pub global: GroupStats,
    /// Per-group merged statistics.
    pub groups: BTreeMap<u32, GroupStats>,
    /// All detected rare peaks (interior + boundary seams), sorted by `row_index`.
    pub peaks: Vec<DetectedPeak>,
    /// Merged M4 plot tiles retaining global extrema and exact source row indices.
    pub tiles: Vec<PlotTile>,
    /// Merged harmonic normal accumulator.
    pub harmonic: HarmonicNormalAccumulator,
}

/// Merge a list of logical `PartitionReduction`s (in any arrival order) into one
/// deterministic `MergedStreamResult`, reconciling partition seams so peaks on
/// chunk boundaries are never missed even without pre-scan halos.
pub fn merge_partitions(
    mut parts: Vec<PartitionReduction>,
    cfg: StreamConfig,
) -> Result<MergedStreamResult, &'static str> {
    cfg.validate()?;
    if parts.is_empty() {
        return Err("cannot_merge_empty_partitions");
    }
    parts.sort_by_key(|p| p.partition_id);
    // Reject duplicate partition IDs to guarantee exactly-once logical commits.
    for w in parts.windows(2) {
        if w[0].partition_id == w[1].partition_id {
            return Err("duplicate_partition_id_in_merge");
        }
    }

    let mut rows_scanned = 0u64;
    let mut accepted_rows = 0u64;
    let mut flagged_rows = 0u64;
    let mut rejected_rows = 0u64;
    let mut global = GroupStats::default();
    let mut groups: BTreeMap<u32, GroupStats> = BTreeMap::new();
    let mut tiles: Vec<PlotTile> = (0..cfg.tile_count).map(PlotTile::empty).collect();
    let mut harmonic = HarmonicNormalAccumulator::new(
        cfg.harmonic_period,
        cfg.harmonics,
        false,
        cfg.tile_t_start,
    )?;
    let mut peak_map: BTreeMap<u64, DetectedPeak> = BTreeMap::new();

    for p in &parts {
        rows_scanned = rows_scanned.saturating_add(p.rows_scanned);
        accepted_rows = accepted_rows.saturating_add(p.accepted_rows);
        flagged_rows = flagged_rows.saturating_add(p.flagged_rows);
        rejected_rows = rejected_rows.saturating_add(p.rejected_rows);
        global.merge(&p.global);
        for (&gid, gs) in &p.groups {
            groups.entry(gid).or_default().merge(gs);
        }
        if p.tiles.len() != tiles.len() {
            return Err("mismatched_tile_count_in_merge");
        }
        for (dst, src) in tiles.iter_mut().zip(&p.tiles) {
            dst.merge(src);
        }
        harmonic.merge(&p.harmonic)?;
        for pk in &p.peaks {
            peak_map.entry(pk.row_index).or_insert(*pk);
        }
    }

    // Reconcile seams between consecutive non-empty partitions using a rolling
    // 2-sample tail so even single-accepted-sample interior partitions preserve
    // every 3-sample peak window across arbitrary partition boundaries.
    let mut prev_tail: Vec<BoundarySample> = Vec::with_capacity(2);
    for p in &parts {
        if p.head_samples.is_empty() {
            continue;
        }
        if !prev_tail.is_empty() {
            let mut bridge = Vec::with_capacity(prev_tail.len() + p.head_samples.len());
            bridge.extend_from_slice(&prev_tail);
            bridge.extend_from_slice(&p.head_samples);
            for w in bridge.windows(3) {
                let (a, b, c) = (w[0], w[1], w[2]);
                if b.value > cfg.peak_threshold && b.value >= a.value && b.value > c.value {
                    peak_map.entry(b.row_index).or_insert(DetectedPeak {
                        row_index: b.row_index,
                        group_id: b.group_id,
                        time: b.time,
                        value: b.value,
                        at_partition_seam: true,
                    });
                }
            }
        }
        for &s in &p.tail_samples {
            if prev_tail.len() == 2 {
                prev_tail.remove(0);
            }
            prev_tail.push(s);
        }
    }

    let peaks: Vec<DetectedPeak> = peak_map.into_values().take(MAX_RETAINED_PEAKS).collect();
    Ok(MergedStreamResult {
        rows_scanned,
        accepted_rows,
        flagged_rows,
        rejected_rows,
        global,
        groups,
        peaks,
        tiles,
        harmonic,
    })
}
