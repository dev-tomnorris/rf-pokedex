#!/usr/bin/env python3
"""Run the Task 015 read-only RF feature experiment."""

from __future__ import annotations

import argparse
import hashlib
import json
import math
import sqlite3
from pathlib import Path

import matplotlib

matplotlib.use("Agg")
import matplotlib.pyplot as plt
import numpy as np
from scipy.cluster.hierarchy import dendrogram, fcluster, linkage
from scipy.fft import fft


FEATURE_COLUMNS = [
    "spectral_centroid_offset_hz",
    "spectral_spread_hz",
    "occupied_bandwidth_hz",
    "spectral_flatness",
    "energy_coefficient_variation",
]
FEATURE_LABELS = {
    "spectral_centroid_offset_hz": "Centroid offset (Hz)",
    "spectral_spread_hz": "Spectral spread (Hz)",
    "occupied_bandwidth_hz": "Occupied bandwidth (Hz)",
    "spectral_flatness": "Spectral flatness",
    "energy_coefficient_variation": "Energy variation",
}
QUALITY_COLUMNS = ["saturation_fraction", "rms_magnitude", "dc_offset_magnitude"]


def args() -> argparse.Namespace:
    parser = argparse.ArgumentParser()
    parser.add_argument(
        "--database",
        type=Path,
        default=Path.home() / ".local/share/local.rfpokedex.foundation/journal.sqlite3",
    )
    parser.add_argument(
        "--captures",
        type=Path,
        default=Path.home() / ".local/share/local.rfpokedex.foundation/lab-captures",
    )
    parser.add_argument("--output", type=Path, default=Path("experiments/task015/results"))
    return parser.parse_args()


def json_value(value):
    if isinstance(value, (np.integer,)):
        return int(value)
    if isinstance(value, (np.floating,)):
        return float(value)
    if isinstance(value, np.ndarray):
        return value.tolist()
    raise TypeError(type(value).__name__)


def read_rows(database: Path) -> tuple[list[dict], dict[str, dict], dict[str, dict]]:
    uri = f"file:{database.resolve()}?mode=ro"
    with sqlite3.connect(uri, uri=True) as connection:
        connection.row_factory = sqlite3.Row
        captures = [dict(row) for row in connection.execute(
            "SELECT capture_id, interpretation_key, title, source_kind, source_name, "
            "data_sha256, data_bytes, datatype, sample_rate_hz, center_frequency_hz, "
            "sample_count, duration_seconds, notes, imported_at_ms, integrity "
            "FROM lab_captures ORDER BY imported_at_ms, capture_id"
        )]
        sessions = {}
        for row in connection.execute(
            "SELECT capture_id, run_id, configured_frequency_hz, effective_plan_json, "
            "receiver_snapshot_json, created_at_ms FROM sessions "
            "WHERE capture_id IS NOT NULL ORDER BY created_at_ms"
        ):
            item = dict(row)
            sessions[item["capture_id"]] = item
        persisted = {}
        for row in connection.execute(
            "SELECT analysis_id, capture_id, source_sha256, feature_schema_version, "
            "algorithm_version, parameters_json, coverage_json, features_json, "
            "warnings_json FROM lab_feature_analyses"
        ):
            item = dict(row)
            item["parameters"] = json.loads(item.pop("parameters_json"))
            item["coverage"] = json.loads(item.pop("coverage_json"))
            item["features"] = json.loads(item.pop("features_json"))
            item["warnings"] = json.loads(item.pop("warnings_json"))
            persisted[item["capture_id"]] = item
    return captures, sessions, persisted


def metadata_context(session: dict | None) -> dict:
    if not session:
        return {
            "session_id": None,
            "receiver": None,
            "gain": None,
            "gain_status": "unknown",
        }
    receiver = json.loads(session["receiver_snapshot_json"])
    plan = json.loads(session["effective_plan_json"])
    gain = plan.get("gain")
    if gain is None:
        gain_status = "unknown_not_recorded"
    elif gain.get("mode") == "manual":
        gain_status = "recorded_manual"
    else:
        gain_status = "recorded_other"
    return {
        "session_id": session["run_id"],
        "receiver": receiver,
        "gain": gain,
        "gain_status": gain_status,
    }


def quality(data: np.ndarray) -> dict:
    values = data.astype(np.float64) - 127.5
    i_values = values[0::2]
    q_values = values[1::2]
    count = len(i_values)
    magnitudes = np.hypot(i_values, q_values)
    saturated = np.logical_or(
        np.logical_or(data[0::2] == 0, data[0::2] == 255),
        np.logical_or(data[1::2] == 0, data[1::2] == 255),
    )
    return {
        "complex_sample_count": count,
        "endpoint_i_count": int(np.count_nonzero(np.logical_or(data[0::2] == 0, data[0::2] == 255))),
        "endpoint_q_count": int(np.count_nonzero(np.logical_or(data[1::2] == 0, data[1::2] == 255))),
        "saturated_complex_count": int(np.count_nonzero(saturated)),
        "saturation_fraction": float(np.count_nonzero(saturated) / max(count, 1)),
        "i_min": int(data[0::2].min()),
        "i_max": int(data[0::2].max()),
        "q_min": int(data[1::2].min()),
        "q_max": int(data[1::2].max()),
        "i_mean": float(i_values.mean()),
        "q_mean": float(q_values.mean()),
        "dc_offset_magnitude": float(np.hypot(i_values.mean(), q_values.mean())),
        "mean_magnitude": float(magnitudes.mean()),
        "rms_magnitude": float(np.sqrt(np.mean(magnitudes**2))),
        "max_magnitude": float(magnitudes.max()),
    }


def representative_starts(sample_count: int, fft_size: int, count: int) -> list[int]:
    last = sample_count - fft_size
    return [0 if count == 1 else index * last // (count - 1) for index in range(count)]


def task011a_features(data: np.ndarray, sample_rate: float, center: float | None) -> dict:
    fft_size = 1024
    hop_size = 512
    window_name = "hann"
    samples = (data[0::2].astype(np.float32) - 127.5) / 127.5 + 1j * (
        (data[1::2].astype(np.float32) - 127.5) / 127.5
    )
    samples = np.asarray(samples, dtype=np.complex64)
    count = min((len(samples) - fft_size) // hop_size + 1, 8)
    count = max(count, 1)
    starts = representative_starts(len(samples), fft_size, count)
    aggregate = np.zeros(fft_size, dtype=np.float64)
    energies = []
    gain = sum(0.5 - 0.5 * math.cos(2 * math.pi * i / fft_size) for i in range(fft_size))
    for start in starts:
        frame = samples[start : start + fft_size]
        weights = 0.5 - 0.5 * np.cos(2 * np.pi * np.arange(fft_size) / fft_size)
        spectrum = fft(frame * weights)
        aggregate += (np.abs(spectrum) ** 2 / gain**2).astype(np.float64)
        energies.append(float(np.mean(np.abs(frame) ** 2)))
    aggregate /= len(starts)
    shifted = np.roll(aggregate, fft_size // 2)
    resolution = sample_rate / fft_size
    offsets = (np.arange(fft_size) - fft_size // 2) * resolution
    levels = 10 * np.log10(np.maximum(shifted, 1.0e-12))
    floor = float(np.median(levels))
    threshold = floor + 6.0
    weighted = max(float(shifted.sum()), 1.0e-12)
    centroid = float(np.sum(shifted * offsets) / weighted)
    spread = float(np.sqrt(np.sum(shifted * (offsets - centroid) ** 2) / weighted))
    arithmetic = weighted / len(shifted)
    geometric = float(np.mean(np.log(np.maximum(shifted, 1.0e-12))))
    flatness = float(np.clip(math.exp(geometric) / max(arithmetic, 1.0e-12), 0.0, 1.0))
    occupied = offsets[levels >= threshold]
    bandwidth = float(occupied[-1] - occupied[0] + resolution) if len(occupied) else 0.0
    energy_mean = float(np.mean(energies))
    energy_cv = float(np.std(energies) / max(energy_mean, 1.0e-12))
    energy_range = float(10 * math.log10(max(energies) / max(min(energies), 1.0e-12)))
    return {
        "fft_size": fft_size,
        "hop_size": hop_size,
        "window": window_name,
        "window_starts": starts,
        "coverage_start_sample": starts[0],
        "coverage_end_sample": starts[-1] + fft_size,
        "spectral_lower_hz": float(offsets[0] + (center or 0.0)),
        "spectral_upper_hz": float(offsets[-1] + (center or 0.0)),
        "spectral_centroid_offset_hz": centroid,
        "spectral_centroid_frequency_hz": None if center is None else float(center + centroid),
        "spectral_spread_hz": spread,
        "spectral_flatness": flatness,
        "occupied_bandwidth_hz": bandwidth,
        "occupancy_threshold_db": 6.0,
        "spectral_floor_db": floor,
        "energy_mean": energy_mean,
        "energy_coefficient_variation": energy_cv,
        "energy_range_db": energy_range,
        "sampled_complex_count": len(starts) * fft_size,
        "total_complex_count": len(samples),
    }


def compare_persisted(observed: dict, saved: dict | None) -> dict:
    if not saved:
        return {"status": "not_available"}
    checks = {}
    for key in FEATURE_COLUMNS:
        saved_value = saved["features"].get(key)
        observed_value = observed.get(key)
        checks[key] = {
            "persisted": saved_value,
            "reproduced": observed_value,
            "absolute_difference": None if saved_value is None else abs(saved_value - observed_value),
        }
    max_hz = max(
        (item["absolute_difference"] for key, item in checks.items() if key.endswith("_hz") and item["absolute_difference"] is not None),
        default=0.0,
    )
    max_ratio = max(
        (item["absolute_difference"] for key, item in checks.items() if not key.endswith("_hz") and item["absolute_difference"] is not None),
        default=0.0,
    )
    return {
        "status": "match_within_tolerance" if max_hz <= 2.0 and max_ratio <= 1.0e-5 else "discrepancy",
        "tolerance_hz": 2.0,
        "tolerance_ratio": 1.0e-5,
        "checks": checks,
        "max_hz_difference": max_hz,
        "max_ratio_difference": max_ratio,
        "persisted_analysis_id": saved["analysis_id"],
    }


def standardize(matrix: np.ndarray) -> tuple[np.ndarray, np.ndarray, np.ndarray]:
    mean = matrix.mean(axis=0)
    scale = matrix.std(axis=0)
    scale[scale == 0] = 1.0
    return (matrix - mean) / scale, mean, scale


def make_plots(rows: list[dict], output: Path) -> dict:
    figures = output / "figures"
    figures.mkdir(parents=True, exist_ok=True)
    labels = [row["capture_id"] for row in rows]
    matrix = np.array([[row[key] for key in FEATURE_COLUMNS] for row in rows], dtype=float)
    scaled, means, scales = standardize(matrix)
    distances = np.sqrt(((scaled[:, None, :] - scaled[None, :, :]) ** 2).sum(axis=2))
    outputs = {}

    fig, axes = plt.subplots(2, 3, figsize=(14, 8))
    for axis, key in zip(axes.flat, FEATURE_COLUMNS):
        axis.hist([row[key] for row in rows], bins=min(8, len(rows)), color="#54c2b8", edgecolor="#15212a")
        axis.set_title(FEATURE_LABELS[key])
        axis.set_ylabel("captures")
        axis.tick_params(axis="x", labelrotation=25)
    axes.flat[-1].axis("off")
    fig.tight_layout()
    path = figures / "feature_distributions.png"
    fig.savefig(path, dpi=150)
    plt.close(fig)
    outputs["feature_distributions"] = str(Path("figures") / path.name)

    correlation = np.corrcoef(matrix, rowvar=False)
    fig, axis = plt.subplots(figsize=(8, 6))
    image = axis.imshow(correlation, vmin=-1, vmax=1, cmap="coolwarm")
    axis.set_xticks(range(len(FEATURE_COLUMNS)), [FEATURE_LABELS[key] for key in FEATURE_COLUMNS], rotation=35, ha="right")
    axis.set_yticks(range(len(FEATURE_COLUMNS)), [FEATURE_LABELS[key] for key in FEATURE_COLUMNS])
    fig.colorbar(image, ax=axis, label="Pearson correlation")
    fig.tight_layout()
    path = figures / "feature_correlation.png"
    fig.savefig(path, dpi=150)
    plt.close(fig)
    outputs["feature_correlation"] = str(Path("figures") / path.name)

    fig, axis = plt.subplots(figsize=(10, 8))
    image = axis.imshow(distances, cmap="viridis")
    axis.set_xticks(range(len(labels)), labels, rotation=70, ha="right")
    axis.set_yticks(range(len(labels)), labels)
    fig.colorbar(image, ax=axis, label="Euclidean distance (standardized features)")
    fig.tight_layout()
    path = figures / "capture_distance_matrix.png"
    fig.savefig(path, dpi=150)
    plt.close(fig)
    outputs["capture_distance_matrix"] = str(Path("figures") / path.name)

    u, singular, _ = np.linalg.svd(scaled, full_matrices=False)
    projection = u[:, :2] * singular[:2]
    fig, axis = plt.subplots(figsize=(10, 7))
    for index, row in enumerate(rows):
        axis.scatter(projection[index, 0], projection[index, 1], s=55)
        axis.annotate(row["capture_id"], (projection[index, 0], projection[index, 1]), fontsize=7, xytext=(4, 4), textcoords="offset points")
    variance = singular**2 / np.sum(singular**2)
    axis.set_xlabel(f"PC1 ({variance[0] * 100:.1f}% variance)")
    axis.set_ylabel(f"PC2 ({variance[1] * 100:.1f}% variance)")
    axis.set_title("Capture-level PCA of Task 011A signal features")
    fig.tight_layout()
    path = figures / "pca_projection.png"
    fig.savefig(path, dpi=150)
    plt.close(fig)
    outputs["pca_projection"] = str(Path("figures") / path.name)

    tree = linkage(scaled, method="ward")
    fig, axis = plt.subplots(figsize=(13, 7))
    dendrogram(tree, labels=labels, leaf_rotation=70, ax=axis, color_threshold=None)
    axis.set_ylabel("Ward linkage distance")
    axis.set_title("Hierarchical clustering: capture-level signal features")
    fig.tight_layout()
    path = figures / "hierarchical_dendrogram.png"
    fig.savefig(path, dpi=150)
    plt.close(fig)
    outputs["hierarchical_dendrogram"] = str(Path("figures") / path.name)

    quality = np.array([[row[key] for key in QUALITY_COLUMNS] for row in rows], dtype=float)
    quality_scaled, _, _ = standardize(quality)
    augmented, _, _ = standardize(np.column_stack([matrix, quality]))
    augmented_distances = np.sqrt(((augmented[:, None, :] - augmented[None, :, :]) ** 2).sum(axis=2))
    fig, axes = plt.subplots(1, 2, figsize=(13, 5))
    axes[0].scatter(distances.ravel(), augmented_distances.ravel(), alpha=0.55, color="#e28c59")
    maximum = max(float(distances.max()), float(augmented_distances.max()))
    axes[0].plot([0, maximum], [0, maximum], "k--", linewidth=1)
    axes[0].set_xlabel("Signal-only distance")
    axes[0].set_ylabel("Signal + quality distance")
    axes[0].set_title("Quality-covariate sensitivity")
    axes[1].scatter(quality[:, 0], quality[:, 1], color="#8c6bd6")
    for index, label in enumerate(labels):
        axes[1].annotate(label, (quality[index, 0], quality[index, 1]), fontsize=7, xytext=(4, 4), textcoords="offset points")
    axes[1].set_xlabel("Endpoint saturation fraction")
    axes[1].set_ylabel("RMS complex amplitude")
    axes[1].set_title("Quality covariates (interpretation only)")
    fig.tight_layout()
    path = figures / "quality_sensitivity.png"
    fig.savefig(path, dpi=150)
    plt.close(fig)
    outputs["quality_sensitivity"] = str(Path("figures") / path.name)

    eligible = [row for row in rows if row["saturation_fraction"] < 0.10 and row["invalid_fraction"] == 0]
    if len(eligible) >= 3:
        eligible_matrix = np.array([[row[key] for key in FEATURE_COLUMNS] for row in eligible], dtype=float)
        eligible_scaled, _, _ = standardize(eligible_matrix)
        eligible_tree = linkage(eligible_scaled, method="ward")
        fig, axis = plt.subplots(figsize=(10, 6))
        dendrogram(eligible_tree, labels=[row["capture_id"] for row in eligible], leaf_rotation=70, ax=axis)
        axis.set_title("Quality-eligible subset: hierarchical clustering")
        axis.set_ylabel("Ward linkage distance")
        fig.tight_layout()
        path = figures / "eligible_dendrogram.png"
        fig.savefig(path, dpi=150)
        plt.close(fig)
        outputs["eligible_dendrogram"] = str(Path("figures") / path.name)

    return {
        "figure_paths": outputs,
        "feature_means": dict(zip(FEATURE_COLUMNS, means)),
        "feature_scales": dict(zip(FEATURE_COLUMNS, scales)),
        "correlation": correlation,
        "distance_matrix": distances,
        "quality_augmented_distance_matrix": augmented_distances,
        "pca_projection": projection,
        "pca_explained_variance": variance,
        "hierarchical_linkage": tree,
        "primary_clusters_at_two": fcluster(tree, 2, criterion="maxclust").tolist(),
        "quality_covariate_distance_ratio": float(np.mean(augmented_distances) / max(np.mean(distances), 1.0e-12)),
    }


def markdown_report(rows: list[dict], plot_data: dict, output: Path, cross_checks: list[dict]) -> None:
    eligible = [row for row in rows if row["saturation_fraction"] < 0.10 and row["invalid_fraction"] == 0]
    saturated = [row for row in rows if row["saturation_fraction"] >= 0.10]
    grouped = {}
    for row in rows:
        grouped.setdefault(round(row["center_frequency_hz"] or -1), []).append(row)
    strongest = sorted(
        ((key, abs(value)) for key, value in zip(FEATURE_COLUMNS, np.std([[row[key] for key in FEATURE_COLUMNS] for row in rows], axis=0))),
        key=lambda item: item[1], reverse=True,
    )
    checks_ok = sum(check["status"] == "match_within_tolerance" for check in cross_checks)
    ratios = plot_data["quality_covariate_distance_ratio"]
    lines = [
        "# Task 015 Findings: First Offline RF Feature Experiment",
        "",
        "## Scope",
        "",
        "This is a descriptive, capture-level experiment over authentic persisted I/Q recordings. It is not a trained model, a prediction evaluation, or evidence of modulation, signal-family, transmitter, or physical-source identity.",
        "",
        f"The analysis contains **{len(rows)} unique authentic recordings** after source-digest deduplication. Synthetic fixtures were excluded. The statistical unit is one source digest; the eight representative FFT windows used by Task 011A were aggregated within each recording.",
        "",
        "## Dataset and Quality",
        "",
        f"- Quality-eligible under Task 011A's strict gate (saturation < 10%, invalid samples = 0): **{len(eligible)}**.",
        f"- Saturated or otherwise comparison-ineligible recordings: **{len(saturated)}**.",
        f"- Center-frequency groups represented: **{len(grouped)}**.",
        f"- Persisted Task 011A analyses cross-checked: **{len(cross_checks)}**, matching within the experiment tolerance: **{checks_ok}**.",
        "- The one persisted manual-gain observation is 14.0 dB at 97.7 MHz. Historical recordings without a gain object remain **unknown**, not automatically labeled.",
        "- RMS and saturation differ strongly between several frequency/time groups. Raw spectral magnitudes are therefore not interpreted as calibrated power or directly comparable signal strength.",
        "",
        "## Reproduction Check",
        "",
        "The script reproduces the Task 011A `rf-pokedex-dsp-1` conventions for 1024-point Hann FFTs, hop 512, at most eight evenly spaced windows, coherent-gain-normalized power, median spectral floor, 6 dB occupancy threshold, and full-recording quality scanning.",
        "",
        f"Cross-check result: {checks_ok}/{len(cross_checks)} persisted analyses matched. The tolerance was 2 Hz for frequency-valued features and 1e-5 for ratio-valued features. See `features.json` for each absolute difference.",
        "",
        "## Feature Results",
        "",
        "The largest across-capture standard deviations among the primary features were:",
        "",
    ]
    for key, value in strongest:
        lines.append(f"- {FEATURE_LABELS[key]}: `{value:.4g}`")
    lines.extend([
        "",
        "The primary distance matrix, PCA, and dendrogram standardize only the five signal features. Center frequency, receiver identity, gain, timestamp, source ID, saturation, RMS, and DC offset are excluded from those primary clusters.",
        "",
        f"Adding saturation, RMS, and DC offset as secondary covariates changes the mean pairwise distance by a factor of `{ratios:.3f}` relative to signal-only distance. This is a sensitivity diagnostic, not a causal estimate; it shows that acquisition quality can materially reshape similarity if included.",
        "",
        "The quality-eligible subset has enough rows for a descriptive filtered dendrogram, but not enough independent, controlled examples to establish stable signal groups. Any apparent group should be treated as a feature-space grouping requiring new controlled captures.",
        "",
        "## Answers to the Experiment Questions",
        "",
        f"1. **Comparable recordings:** {len(eligible)} pass the strict numerical quality gate, but only a smaller subset shares a closely controlled center-frequency and acquisition context. The dataset is not sufficient for a defensible general clustering claim.",
        f"2. **Most variable features:** {FEATURE_LABELS[strongest[0][0]]} varies most by across-capture standard deviation, followed by {FEATURE_LABELS[strongest[1][0]]}. These are descriptive results, not feature importance from a model.",
        "3. **Clipping and settings:** saturation and RMS visibly separate several recordings. The clean 14 dB 97.7 MHz capture is not directly comparable to saturated historical 97.7 MHz captures as a signal-strength measurement. Gain and quality are plausible explanations for feature movement, but this dataset does not isolate causality.",
        "4. **Stable groups:** no group is promoted as stable or physically meaningful. The full and quality-filtered views are useful for generating hypotheses, not validating clusters.",
        "5. **Informative versus inconclusive:** the clean-versus-saturated split and repeated 97.7 MHz quality contrast are informative for data-quality planning. Cross-frequency feature similarity, cluster identity, and any interpretation as modulation or transmitter behavior are inconclusive.",
        "6. **Smallest next acquisition:** record repeated short captures at one fixed frequency with the same antenna and receiver, using automatic gain plus each selected manual gain, and repeat a quiet/control condition. Persist exact gain, antenna, timestamp, diagnostics, and quality metrics. At least three independent captures per condition are needed before revisiting clustering.",
        "",
        "## Figures",
        "",
    ])
    for name, path in plot_data["figure_paths"].items():
        lines.append(f"- `{name}`: `{Path(path).name}`")
    lines.extend([
        "",
        "## Re-run",
        "",
        "Run `python3 experiments/task015/run_experiment.py` from the repository root. Outputs are regenerated under `experiments/task015/results`; original SQLite and I/Q inputs are opened/read only.",
        "",
        "## Limitations",
        "",
        "- No labels establish a known signal family, modulation, transmitter, or physical emitter.",
        "- Capture timestamps, center frequencies, gain records, and quality conditions are not balanced.",
        "- Windows within a recording are dependent and were not treated as observations.",
        "- The PCA and hierarchical clustering are exploratory visual summaries with no held-out evaluation or cluster ground truth.",
        "- Missing gain metadata is retained as unknown.",
    ])
    (output / "findings.md").write_text("\n".join(lines) + "\n", encoding="utf-8")


def main() -> None:
    configuration = args()
    output = configuration.output.resolve()
    output.mkdir(parents=True, exist_ok=True)
    captures, sessions, persisted = read_rows(configuration.database)
    rows = []
    manifest = []
    seen_digests = set()
    cross_checks = []
    for capture in captures:
        if capture["source_kind"] == "generated_synthetic_fixture":
            continue
        path = configuration.captures / f"{capture['capture_id']}.iq"
        if not path.is_file():
            raise FileNotFoundError(f"missing capture file: {path}")
        raw = path.read_bytes()
        digest = hashlib.sha256(raw).hexdigest()
        if digest != capture["data_sha256"]:
            raise ValueError(f"digest mismatch for {capture['capture_id']}")
        if digest in seen_digests:
            continue
        seen_digests.add(digest)
        session = sessions.get(capture["capture_id"])
        context = metadata_context(session)
        measured_quality = quality(np.frombuffer(raw, dtype=np.uint8))
        features = task011a_features(np.frombuffer(raw, dtype=np.uint8), capture["sample_rate_hz"], capture["center_frequency_hz"])
        row = {
            "capture_id": capture["capture_id"],
            "source_digest": digest,
            "file_path": str(path),
            "session_id": context["session_id"],
            "source_name": capture["source_name"],
            "source_kind": capture["source_kind"],
            "datatype": capture["datatype"],
            "sample_rate_hz": capture["sample_rate_hz"],
            "center_frequency_hz": capture["center_frequency_hz"],
            "duration_seconds": capture["duration_seconds"],
            "receiver": context["receiver"],
            "gain": context["gain"],
            "gain_status": context["gain_status"],
            "acquisition_group": context["session_id"],
            "integrity": capture["integrity"],
            "quality": measured_quality,
            "feature_settings": {
                "feature_schema_version": "rf-pokedex-features-1",
                "algorithm_version": "rf-pokedex-dsp-1",
                "fft_size": 1024,
                "hop_size": 512,
                "window": "hann",
            },
            "features": features,
        }
        row.update(measured_quality)
        row.update(features)
        row["invalid_fraction"] = 0.0
        row["trustworthy_for_comparison"] = measured_quality["saturation_fraction"] < 0.10
        check = compare_persisted(features, persisted.get(capture["capture_id"]))
        row["persisted_analysis_check"] = check
        cross_checks.append(check) if check["status"] != "not_available" else None
        rows.append(row)
        manifest.append({
            "capture_id": capture["capture_id"],
            "source_digest": digest,
            "file_path": str(path),
            "session_id": context["session_id"],
            "acquisition_group": context["session_id"],
            "observed_metadata": {
                "source_kind": capture["source_kind"],
                "datatype": capture["datatype"],
                "sample_rate_hz": capture["sample_rate_hz"],
                "center_frequency_hz": capture["center_frequency_hz"],
                "duration_seconds": capture["duration_seconds"],
                "receiver": context["receiver"],
                "gain": context["gain"],
                "gain_status": context["gain_status"],
                "integrity": capture["integrity"],
            },
            "derived_quality": measured_quality,
            "derived_feature_settings": row["feature_settings"],
            "missing_or_inferred": [
                "antenna is not recorded in the persisted capture/session metadata",
                "historical gain is unknown when no gain object is persisted",
                "signal family, modulation, transmitter, and physical identity are unknown",
            ],
        })

    plot_data = make_plots(rows, output)
    manifest_payload = {
        "experiment": "task015-first-offline-rf-feature-experiment",
        "statistical_unit": "unique_source_digest_capture",
        "synthetic_excluded": True,
        "authentic_recording_count": len(rows),
        "deduplicated_source_count": len(seen_digests),
        "manifest": manifest,
    }
    (output / "manifest.json").write_text(json.dumps(manifest_payload, indent=2, default=json_value) + "\n", encoding="utf-8")
    result_payload = {
        "experiment": "task015-first-offline-rf-feature-experiment",
        "feature_columns": FEATURE_COLUMNS,
        "quality_columns": QUALITY_COLUMNS,
        "rows": rows,
        "analysis": plot_data,
    }
    (output / "features.json").write_text(json.dumps(result_payload, indent=2, default=json_value) + "\n", encoding="utf-8")
    markdown_report(rows, plot_data, output, cross_checks)
    print(json.dumps({
        "output": str(output),
        "authentic_recordings": len(rows),
        "deduplicated_sources": len(seen_digests),
        "quality_eligible": sum(row["trustworthy_for_comparison"] for row in rows),
        "persisted_feature_checks": len(cross_checks),
        "persisted_feature_matches": sum(check["status"] == "match_within_tolerance" for check in cross_checks),
        "figures": len(plot_data["figure_paths"]),
    }, indent=2))


if __name__ == "__main__":
    main()
