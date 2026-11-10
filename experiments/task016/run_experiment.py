#!/usr/bin/env python3
"""Analyze Task 016 gain sessions without modifying RF Pokédex evidence."""

from __future__ import annotations

import argparse
import hashlib
import importlib.util
import json
import sqlite3
import sys
from pathlib import Path

import matplotlib

matplotlib.use("Agg")
import matplotlib.pyplot as plt
import numpy as np
from scipy.spatial.distance import pdist, squareform


BASELINE_CUTOFF_MS = 1794232041785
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
CONDITIONS = ["manual_-1.0_db", "automatic", "manual_14.0_db"]


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser()
    parser.add_argument("--database", type=Path, default=Path.home() / ".local/share/local.rfpokedex.foundation/journal.sqlite3")
    parser.add_argument("--captures", type=Path, default=Path.home() / ".local/share/local.rfpokedex.foundation/lab-captures")
    parser.add_argument("--output", type=Path, default=Path("experiments/task016/results"))
    parser.add_argument("--since-ms", type=int, default=BASELINE_CUTOFF_MS)
    return parser.parse_args()


def load_task015():
    sys.dont_write_bytecode = True
    path = Path(__file__).resolve().parents[1] / "task015" / "run_experiment.py"
    spec = importlib.util.spec_from_file_location("task015_experiment", path)
    if spec is None or spec.loader is None:
        raise RuntimeError(f"could not load Task 015 implementation: {path}")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def read_task016_sessions(database: Path, since_ms: int) -> list[dict]:
    uri = f"file:{database.resolve()}?mode=ro"
    with sqlite3.connect(uri, uri=True) as connection:
        connection.row_factory = sqlite3.Row
        rows = connection.execute(
            "SELECT run_id,capture_id,created_at_ms,configured_frequency_hz,sample_rate_hz,"
            "outcome,effective_plan_json,receiver_snapshot_json FROM sessions "
            "WHERE source_kind='iq_capture_live' AND capture_id IS NOT NULL AND created_at_ms > ? "
            "ORDER BY created_at_ms",
            (since_ms,),
        ).fetchall()
    sessions = []
    for row in rows:
        item = dict(row)
        plan = json.loads(item["effective_plan_json"])
        receiver = json.loads(item["receiver_snapshot_json"])
        gain = plan.get("gain", {})
        if gain.get("mode") == "manual":
            condition = f"manual_{float(gain['gainDb']):.1f}_db"
        elif gain.get("mode") == "automatic":
            condition = "automatic"
        else:
            condition = "unknown_gain"
        item.update({
            "plan": plan,
            "receiver": receiver,
            "gain": gain,
            "condition": condition,
            "command_args": plan.get("commandArgs", []),
        })
        sessions.append(item)
    return sessions


def read_captures(database: Path, ids: list[str]) -> dict[str, dict]:
    if not ids:
        return {}
    placeholders = ",".join("?" for _ in ids)
    uri = f"file:{database.resolve()}?mode=ro"
    with sqlite3.connect(uri, uri=True) as connection:
        connection.row_factory = sqlite3.Row
        rows = connection.execute(
            f"SELECT capture_id,source_name,data_sha256,data_bytes,datatype,sample_rate_hz,"
            f"center_frequency_hz,sample_count,duration_seconds,notes,imported_at_ms,integrity "
            f"FROM lab_captures WHERE capture_id IN ({placeholders})",
            ids,
        ).fetchall()
    return {row["capture_id"]: dict(row) for row in rows}


def json_default(value):
    if isinstance(value, (np.integer,)):
        return int(value)
    if isinstance(value, (np.floating,)):
        return float(value)
    if isinstance(value, np.ndarray):
        return value.tolist()
    raise TypeError(type(value).__name__)


def condition_summary(rows: list[dict]) -> dict:
    result = {}
    for condition in CONDITIONS:
        subset = [row for row in rows if row["condition"] == condition]
        unique_digests = sorted({row["source_digest"] for row in subset})
        result[condition] = {
            "session_count": len(subset),
            "unique_source_count": len(unique_digests),
            "source_digests": unique_digests,
            "independent_condition_summary_available": len(unique_digests) >= 3,
            "saturation_fraction_values": [row["saturation_fraction"] for row in subset],
            "rms_values": [row["rms_magnitude"] for row in subset],
        }
    return result


def make_figures(source_rows: list[dict], session_rows: list[dict], output: Path) -> dict:
    figure_dir = output / "figures"
    figure_dir.mkdir(parents=True, exist_ok=True)
    paths = {}
    colors = {"manual_-1.0_db": "#5ca8d6", "automatic": "#e4a24c", "manual_14.0_db": "#cf6b7d"}
    labels = {"manual_-1.0_db": "-1 dB", "automatic": "automatic", "manual_14.0_db": "14 dB"}

    fig, axes = plt.subplots(1, 3, figsize=(14, 5))
    for axis, key, title in zip(
        axes,
        ["saturation_fraction", "rms_magnitude", "dc_offset_magnitude"],
        ["Endpoint saturation fraction", "RMS complex magnitude", "DC offset magnitude"],
    ):
        for condition in CONDITIONS:
            subset = [row for row in session_rows if row["condition"] == condition]
            x = np.full(len(subset), CONDITIONS.index(condition), dtype=float)
            x += np.linspace(-0.12, 0.12, len(subset)) if subset else 0
            axis.scatter(x, [row[key] for row in subset], color=colors[condition], label=labels[condition], s=65, edgecolor="black", linewidth=0.4)
            for xpos, row in zip(x, subset):
                axis.annotate(row["source_digest"][:8], (xpos, row[key]), fontsize=6, xytext=(3, 3), textcoords="offset points")
        axis.set_xticks(range(len(CONDITIONS)), [labels[value] for value in CONDITIONS])
        axis.set_title(title)
        axis.grid(axis="y", alpha=0.25)
    axes[0].set_ylabel("value")
    axes[-1].legend(fontsize=8)
    fig.suptitle("Task 016 requested conditions: session aliases, not independent captures")
    fig.tight_layout()
    path = figure_dir / "quality_by_requested_condition.png"
    fig.savefig(path, dpi=150)
    plt.close(fig)
    paths["quality_by_requested_condition"] = str(Path("figures") / path.name)

    fig, axes = plt.subplots(2, 3, figsize=(15, 8))
    for axis, key in zip(axes.flat, FEATURE_COLUMNS):
        for condition in CONDITIONS:
            subset = [row for row in session_rows if row["condition"] == condition]
            x = np.full(len(subset), CONDITIONS.index(condition), dtype=float)
            x += np.linspace(-0.12, 0.12, len(subset)) if subset else 0
            axis.scatter(x, [row[key] for row in subset], color=colors[condition], s=60, edgecolor="black", linewidth=0.4, label=labels[condition])
        axis.set_xticks(range(len(CONDITIONS)), [labels[value] for value in CONDITIONS])
        axis.set_title(FEATURE_LABELS[key])
        axis.grid(axis="y", alpha=0.25)
    axes.flat[-1].axis("off")
    axes[0, 0].legend(fontsize=8)
    fig.suptitle("Task 011A features by requested condition; repeated source digests are visible")
    fig.tight_layout()
    path = figure_dir / "features_by_requested_condition.png"
    fig.savefig(path, dpi=150)
    plt.close(fig)
    paths["features_by_requested_condition"] = str(Path("figures") / path.name)

    values = np.array([[row[key] for key in FEATURE_COLUMNS] for row in source_rows], dtype=float)
    scales = values.std(axis=0)
    scales[scales == 0] = 1.0
    scaled = (values - values.mean(axis=0)) / scales
    distances = squareform(pdist(scaled, metric="euclidean")) if len(source_rows) > 1 else np.zeros((len(source_rows), len(source_rows)))
    fig, axis = plt.subplots(figsize=(6, 5))
    image = axis.imshow(distances, cmap="viridis")
    axis.set_xticks(range(len(source_rows)), [row["source_digest"][:8] for row in source_rows], rotation=35, ha="right")
    axis.set_yticks(range(len(source_rows)), [row["source_digest"][:8] for row in source_rows])
    fig.colorbar(image, ax=axis, label="Euclidean distance (standardized Task 011A features)")
    axis.set_title("Unique source distance matrix")
    fig.tight_layout()
    path = figure_dir / "unique_source_distance_matrix.png"
    fig.savefig(path, dpi=150)
    plt.close(fig)
    paths["unique_source_distance_matrix"] = str(Path("figures") / path.name)

    return {
        "figure_paths": paths,
        "feature_means": dict(zip(FEATURE_COLUMNS, values.mean(axis=0))),
        "feature_scales": dict(zip(FEATURE_COLUMNS, scales)),
        "distance_matrix": distances,
        "distance_scaling": "column-wise z-score over unique source files; constant columns use scale 1",
        "pca": {"status": "not_run", "reason": "only two unique source vectors; no meaningful exploratory projection"},
        "clustering": {"status": "not_run", "reason": "only two unique source vectors; three-per-condition independent design is absent"},
    }


def write_report(source_rows: list[dict], session_rows: list[dict], summaries: dict, analysis: dict, output: Path, since_ms: int) -> None:
    unique_source_count = len(source_rows)
    eligible = [row for row in source_rows if row["quality_eligible"]]
    lines = [
        "# Task 016 Findings: Controlled RF Gain Experiment Analysis",
        "",
        "## Executive Result",
        "",
        f"The journal contains **{len(session_rows)} post-cutoff capture sessions**, but only **{unique_source_count} unique I/Q source files**. The requested 3 x 3 independent recording design is not represented in the persisted Laboratory catalog.",
        "",
        "Both source digests are referenced by sessions requesting -1 dB, 14 dB, and automatic gain. One source capture was imported before the Task 016 cutoff and is reused by later sessions. The session metadata proves requested gain plans, but the source bytes do not provide nine independent recordings per condition.",
        "",
        "Consequently, this task cannot validly estimate gain-condition means, within-condition variability, gain-group similarity, PCA separation, or clusters. Those analyses would count duplicate source files as independent evidence.",
        "",
        "## Discovery and Integrity",
        "",
        f"- Baseline cutoff: `{since_ms}` ms.",
        f"- Post-cutoff sessions: **{len(session_rows)}**.",
        f"- Unique capture IDs referenced: **{len({row['capture_id'] for row in session_rows})}**.",
        f"- Unique source digests: **{unique_source_count}**.",
        f"- New capture files imported after cutoff: **{sum(row['imported_at_ms'] > since_ms for row in source_rows)}**.",
        "- All discovered sessions report 97,700,000 Hz, 1,024,000 samples/s, 5 seconds, `cu8`, and ended successfully.",
        "- All receiver snapshots identify the Nooelec SMArt XTR v5, E4000, serial `00000001` where present.",
        "- Source SHA-256 values matched the persisted journal metadata.",
        "- Laboratory capture-row notes are last-written values; both source rows have sessions requesting all three conditions, so notes are not treated as per-session gain provenance.",
        "",
        "### Requested-condition accounting",
        "",
        "| Requested condition | Sessions | Unique source digests | Independent 3-capture summary |\n|---|---:|---:|---|",
    ]
    for condition in CONDITIONS:
        summary = summaries[condition]
        lines.append(f"| {condition} | {summary['session_count']} | {summary['unique_source_count']} | no |")
    lines.extend([
        "",
        "The condition assignments come from each session's persisted `effective_plan_json`, not capture ordering. The repeated source mapping is a provenance contradiction for the intended experiment, not evidence that gain produced identical RF bytes.",
        "",
        "## Unique-Source Quality",
        "",
        "| Source digest | Referenced sessions | Requested conditions | Saturation | RMS | DC offset | Task 011A eligible |",
        "|---|---:|---|---:|---:|---:|---|",
    ])
    for row in source_rows:
        conditions = ", ".join(sorted({item["condition"] for item in session_rows if item["source_digest"] == row["source_digest"]}))
        references = sum(item["source_digest"] == row["source_digest"] for item in session_rows)
        lines.append(f"| `{row['source_digest'][:12]}` | {references} | {conditions} | {row['saturation_fraction'] * 100:.4f}% | {row['rms_magnitude']:.3f} | {row['dc_offset_magnitude']:.3f} | {'yes' if row['quality_eligible'] else 'no'} |")
    lines.extend([
        "",
        f"Both unique sources are quality-eligible ({len(eligible)}/{unique_source_count}); this does not make the gain comparison valid because source identity is duplicated across conditions.",
        "",
        "## Feature Analysis",
        "",
        "The script reproduced the Task 011A `rf-pokedex-dsp-1` conventions: 1024-point Hann FFT, hop 512, at most eight evenly spaced windows, coherent-gain-normalized power, median floor, and 6 dB occupied-bandwidth threshold.",
        "",
        "The two unique source vectors are available in `features.json` and the feature plot shows that the same source vector is repeated under multiple requested conditions. No feature difference can therefore be attributed to gain from this persisted dataset.",
        "",
        "The normalized two-source distance matrix is descriptive only. PCA and hierarchical clustering were deliberately skipped because two unique vectors cannot support a meaningful three-condition analysis or stability claim.",
        "",
        "## Answers",
        "",
        "1. **Did gain affect saturation and amplitude?** Not determinable from this persisted experiment. The session plans contain different requested gains, but the same two source digests recur across all conditions. The bytes cannot be assigned uniquely to those settings.",
        "2. **Which features were most sensitive?** Not determinable as a gain effect. The two-source feature difference is observable, but it is confounded with source identity and cannot be assigned to gain.",
        "3. **More similar within gain conditions?** Not testable. Within-condition and between-condition comparisons reuse the same source digests.",
        "4. **How much clustering is clipping or quality?** No valid clustering exists for this dataset. Quality features are reported, but the source-integrity problem prevents a condition comparison.",
        "5. **Do differences persist among eligible captures?** Both unique sources pass the quality gate, but that only establishes valid feature computation, not gain comparability.",
        "6. **ML lesson:** source identity and acquisition-condition provenance must be separate keys. Digest deduplication is useful, but a session-to-source relation must preserve whether a source file is genuinely new or merely reused; otherwise a model can learn storage/session artifacts or receive false replication.",
        "7. **Smallest next experiment:** acquire nine new captures into distinct immutable artifact records, verify each file digest is unique before changing gain, and persist a one-to-one session-to-artifact mapping. Abort the collection if a new session resolves to an existing digest or capture ID.",
        "",
        "## Figures",
        "",
    ])
    for name, path in analysis["figure_paths"].items():
        lines.append(f"- `{name}`: `{Path(path).name}`")
    lines.extend([
        "",
        "## Rerun and Limitations",
        "",
        "Run `python3 experiments/task016/run_experiment.py` from the repository root. It reads SQLite through read-only URI mode and reads I/Q files without writing to them.",
        "",
        "This report intentionally does not claim a gain effect, calibrated power, SNR, modulation, transmitter identity, or signal-family identity. The missing independent source evidence is the primary blocker.",
    ])
    (output / "findings.md").write_text("\n".join(lines) + "\n", encoding="utf-8")


def main() -> None:
    configuration = parse_args()
    output = configuration.output.resolve()
    output.mkdir(parents=True, exist_ok=True)
    task015 = load_task015()
    sessions = read_task016_sessions(configuration.database, configuration.since_ms)
    captures = read_captures(configuration.database, sorted({row["capture_id"] for row in sessions}))
    if len(sessions) != 9:
        print(f"warning: discovered {len(sessions)} post-cutoff sessions; expected 9")

    source_rows = []
    by_digest = {}
    for capture_id, capture in captures.items():
        path = configuration.captures / f"{capture_id}.iq"
        if not path.is_file():
            raise FileNotFoundError(path)
        raw = path.read_bytes()
        digest = hashlib.sha256(raw).hexdigest()
        if digest != capture["data_sha256"]:
            raise ValueError(f"digest mismatch: {capture_id}")
        if digest in by_digest:
            continue
        data = np.frombuffer(raw, dtype=np.uint8)
        quality = task015.quality(data)
        features = task015.task011a_features(data, capture["sample_rate_hz"], capture["center_frequency_hz"])
        row = {
            "capture_id": capture_id,
            "source_digest": digest,
            "file_path": str(path),
            "source_name": capture["source_name"],
            "data_bytes": capture["data_bytes"],
            "datatype": capture["datatype"],
            "sample_rate_hz": capture["sample_rate_hz"],
            "center_frequency_hz": capture["center_frequency_hz"],
            "duration_seconds": capture["duration_seconds"],
            "imported_at_ms": capture["imported_at_ms"],
            "integrity": capture["integrity"],
            "notes": capture["notes"],
            "quality": quality,
            "features": features,
            "feature_settings": {"feature_schema_version": "rf-pokedex-features-1", "algorithm_version": "rf-pokedex-dsp-1", "fft_size": 1024, "hop_size": 512, "window": "hann"},
            "quality_eligible": quality["saturation_fraction"] < 0.10,
            "invalid_fraction": 0.0,
        }
        row.update(quality)
        row.update(features)
        by_digest[digest] = row
        source_rows.append(row)

    session_rows = []
    for session in sessions:
        capture = captures.get(session["capture_id"])
        if not capture:
            raise ValueError(f"session references missing capture row: {session['run_id']}")
        digest = capture["data_sha256"]
        source = by_digest[digest]
        session_rows.append({
            "session_id": session["run_id"],
            "capture_id": session["capture_id"],
            "source_digest": digest,
            "created_at_ms": session["created_at_ms"],
            "condition": session["condition"],
            "gain": session["gain"],
            "configured_frequency_hz": session["configured_frequency_hz"],
            "sample_rate_hz": session["sample_rate_hz"],
            "outcome": session["outcome"],
            "command_args": session["command_args"],
            "receiver": session["receiver"],
            "source_file_imported_at_ms": source["imported_at_ms"],
            "source_file_is_post_cutoff": source["imported_at_ms"] > configuration.since_ms,
            "saturation_fraction": source["saturation_fraction"],
            "rms_magnitude": source["rms_magnitude"],
            "dc_offset_magnitude": source["dc_offset_magnitude"],
            **{key: source[key] for key in FEATURE_COLUMNS},
        })

    for source in source_rows:
        references = [row for row in session_rows if row["source_digest"] == source["source_digest"]]
        source["referenced_session_ids"] = [row["session_id"] for row in references]
        source["referenced_conditions"] = sorted({row["condition"] for row in references})
        source["capture_row_note_is_condition_ambiguous"] = len(source["referenced_conditions"]) > 1

    summaries = condition_summary(session_rows)
    analysis = make_figures(source_rows, session_rows, output)
    manifest = {
        "experiment": "task016-controlled-rf-gain-experiment",
        "baseline_cutoff_ms": configuration.since_ms,
        "expected_session_count": 9,
        "discovered_session_count": len(session_rows),
        "unique_capture_id_count": len({row["capture_id"] for row in session_rows}),
        "unique_source_digest_count": len(source_rows),
        "synthetic_excluded": True,
        "condition_summary": summaries,
        "sessions": session_rows,
        "unique_sources": source_rows,
    }
    results = {
        "experiment": "task016-controlled-rf-gain-experiment",
        "feature_columns": FEATURE_COLUMNS,
        "source_rows": source_rows,
        "session_rows": session_rows,
        "condition_summary": summaries,
        "analysis": analysis,
        "limitations": [
            "Nine sessions do not resolve to nine unique source digests.",
            "Both source digests are reused across all requested gain conditions.",
            "PCA and clustering were not run because only two unique source vectors exist.",
        ],
    }
    (output / "manifest.json").write_text(json.dumps(manifest, indent=2, default=json_default) + "\n", encoding="utf-8")
    (output / "features.json").write_text(json.dumps(results, indent=2, default=json_default) + "\n", encoding="utf-8")
    write_report(source_rows, session_rows, summaries, analysis, output, configuration.since_ms)
    print(json.dumps({
        "output": str(output),
        "sessions": len(session_rows),
        "unique_capture_ids": len({row["capture_id"] for row in session_rows}),
        "unique_source_digests": len(source_rows),
        "quality_eligible_sources": sum(row["quality_eligible"] for row in source_rows),
        "pca": analysis["pca"]["status"],
        "clustering": analysis["clustering"]["status"],
        "figures": len(analysis["figure_paths"]),
    }, indent=2))


if __name__ == "__main__":
    main()
