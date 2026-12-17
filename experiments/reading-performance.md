# Reading performance

Status: pending. Compare page-turn latency, book opening time, rendering consistency and navigation using the same legally shareable test files and comparable settings.

## Protocol

- Record date, device model and hardware revision, firmware version, book/format, font, margins, refresh mode, battery level, frontlight setting and Wi-Fi state.
- Record cold startup (power on to usable library), book opening (tap to readable page), and chapter/menu navigation. Repeat each at least 5 times.
- Record at least 30 forward page turns per configuration. Use external video at a known frame rate; measure input to stable readable content. Report median, p95, sample count and frame-rate uncertainty. Separate full and partial refreshes.
- Record visible ghosting, dropped inputs, rendering defects and subjective responsiveness separately.
- Record memory use only if a supported measurement is available. State the metric (for example process RSS or free heap) and sampling method; do not compare unlike metrics as equivalents.
- Verify progress survives a restart. Compare battery drain over matched reading sessions and record battery level, duration and settings.
- Save raw timing data without private device identifiers or book content. Mark unavailable measurements N/A.

Use the [device comparison](device-comparison.md) and [Coding Career Handbook experiment](coding-career-handbook.md). No performance claims until measurements are recorded.
