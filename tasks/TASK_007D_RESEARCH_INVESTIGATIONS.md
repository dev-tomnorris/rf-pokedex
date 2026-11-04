# Task 007D-A — Investigation Foundation and Initial Field Guide

**Status:** Complete. Automated validation and human acceptance passed on Omarchy.

## Purpose

007D-A turns saved real survey, Journal, Laboratory and decoder evidence into a
research notebook. An investigation is a human activity, not an identified
transmitter. Unknown identity is the normal starting state.

## Durable model

- `investigations` stores a user title, optional description, optional frequency
  or range, identity status, archive state and timestamps.
- `research_entries` stores timestamped `hypothesis`, `observation`, `question`,
  `conclusion` and `note` entries. Hypothesis status is user-controlled and is
  never derived from RF measurements.
- `investigation_evidence` stores stable typed IDs. Valid source types are real
  Journal sessions, real rtl_433 observations, real survey candidates and
  verified non-synthetic Laboratory captures. I/Q bytes are referenced, not
  copied.
- `collection_specimens` and `specimen_evidence` add deliberate curation for
  unidentified or tentative survey/capture discoveries while leaving legacy
  rtl_433 discoveries unchanged.

All writes validate source existence, source provenance and foreign keys in one
SQLite transaction. Missing source rows are reported as unavailable; they are
not recreated or silently substituted.

## Deterministic Field Guide

Guide version `field-guide-2` uses deterministic evidence rules for relative
FFT prominence, repeated survey passes, bounded candidate regions, capture
metadata, tuner-artifact caution, completed empty surveys, and the difference
between measured RF energy and decoded protocol data. Rules trigger only when
the linked source and required metadata make them applicable. Each rule returns
four explicit sections: **measured**, **may suggest**, **unknown**, and **next
experiment**. Missing or insufficient metadata produces an explicit limitation,
not a fabricated conclusion.

Measured statements use linked source fields such as candidate prominence,
observed survey passes, completed survey windows, candidate counts, I/Q
datatype/sample rate/duration, and decoder observation timestamps. No rule
claims calibrated power, modulation, station, protocol, transmitter location or
unique physical identity. Human-authored hypotheses and conclusions remain
separate timestamped research entries.

## Acceptance boundary

The operator can reopen a real 97.7 MHz survey or I/Q capture, create and name
an investigation, attach the original evidence, read field-guide-2, add
observations/hypotheses/questions/conclusions, curate an unidentified or
tentative specimen, restart, and navigate between Collection, Journal and
Laboratory. Evidence cards open their exact supported source; survey candidates
return to their originating Journal session and I/Q captures return to
Laboratory. Existing specimens are detected so the investigation does not
accidentally promote a duplicate. A separate 433.92 MHz investigation does not
require a decoder result. Synthetic fixture material remains visibly separate
and cannot be attached or promoted.

Collection is functional and evidence-backed, but richer specimen presentation
is future work. Source classification and physical transmitter identity remain
distinct, and the Field Guide is not automatic signal identification.

## Not in 007D-A

SatDump, ML, LLM inference, automatic identity/classification, new acquisition
engines, real-time spectrum redesign, or automatic peak promotion. 007D-B is
reserved for reviewed guided experiments and richer bounded comparisons.
007D-C is the proposed future milestone for optional local LLM explanations;
it must remain grounded in structured evidence and uncertainty and cannot
replace measurements, decoding, or human conclusions.
