# Task 016: Controlled RF Gain Experiment Analysis

This is a read-only offline analysis of the post-Task-015 gain sessions. It
does not modify the Tauri application, SQLite journal, or I/Q recordings.

## Run

From the repository root:

```bash
python3 experiments/task016/run_experiment.py \
  --database "$HOME/.local/share/local.rfpokedex.foundation/journal.sqlite3" \
  --captures "$HOME/.local/share/local.rfpokedex.foundation/lab-captures" \
  --output experiments/task016/results
```

The default baseline cutoff is the Task 015 inventory boundary
`1794232041785` milliseconds. Override it with `--since-ms` when an explicitly
different assessment boundary is required.

Requirements are Python 3.10+, NumPy, SciPy, and Matplotlib. The script loads
the Task 015 implementation for quality and Task 011A feature reproduction;
it adds no application dependencies.

## Important source-integrity result

The journal contains nine post-cutoff capture sessions, but the sessions point
to only two capture IDs/source digests. Both source digests are reused across
the requested -1 dB, 14 dB, and automatic conditions. One of the two capture
IDs was imported before the cutoff. Therefore the requested 3 x 3 independent
recording design is not present in the persisted evidence.

The report analyzes unique source files, lists every session alias, and does not
compute condition-level gain effects or pretend that repeated references are
independent captures. PCA and clustering are skipped because two unique source
vectors cannot support a meaningful result.
