# Local rtl_433 25.12 Verification

Verified locally on 2026-10-31 before Task 005 implementation:

```text
$ command -v rtl_433
/usr/bin/rtl_433
$ rtl_433 -V
rtl_433 version 25.12 (2025-12-12) inputs file rtl_tcp RTL-SDR SoapySDR with TLS
```

No-acquisition help probes confirmed these installed options and meanings:

- `-d :<serial>` selects an RTL-SDR by USB serial; the help also reports index and other input forms.
- `-f <frequency>` selects a center frequency and may be repeated for hopping.
- `-H <seconds>` sets the hop interval.
- `-s <sample rate>` sets the sample rate; the local help reports a 250000 Hz default.
- `-F json` selects line-oriented JSON output.
- `-T <seconds>` bounds live runtime.
- `-c <path>` selects a configuration file; the supervisor uses `/dev/null` to exclude ambient config files.

The authoritative upstream `STARTING.md` and `OPERATION.md` documentation was also checked. It confirms repeated `-f` values form a hop list, `-H` controls time on each frequency, and `rtl_433` visits one frequency at a time. These facts do not establish RF reception or decoder success.

Task 005 uses only the verified behavior above. It does not claim continuous coverage, measured tune timestamps, a physical sensor decode, or support for other receiver families.
