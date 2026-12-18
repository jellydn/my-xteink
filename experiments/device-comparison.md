# Device comparison: X4 Classic vs Kindle Paperwhite 4

Status: planned (2026-12-17). X4C is in transit. Kindle PW4 is available on firmware 5.18.1 with Inkwell 1.1.0 in daily use; KOReader and the other third-party readers were removed on 2026-12-17. No objective measurements have been recorded for either device yet, and no page-turn numbers are claimed.

| Test | X4C stock | X4C CrossPoint | X4C CrossInk | PW4 stock UI | PW4 Inkwell Books |
|---|---|---|---|---|---|
| Cold startup | Pending | Pending | Pending | Pending | Pending |
| Book opening | Pending | Pending | Pending | Pending | Pending |
| Page-turn latency (median/p95) | Pending | Pending | Pending | Pending | Pending |
| Navigation responsiveness | Pending | Pending | Pending | Pending | Pending |
| Rendering and ghosting | Pending | Pending | Pending | Pending | Pending |
| Progress after restart | Pending | Pending | Pending | Pending | Pending |
| Memory usage (where measurable) | Pending | Pending | Pending | Pending | Pending |
| Battery drain | Pending | Pending | Pending | Pending | Pending |

Two qualitative findings are already recorded for the PW4, both about porting rather than speed. CrossPoint booted and ran under Inkwell while v0.3.2 still froze from the stock UI; build 1df1b8d (2026-12-17) fixed that freeze too, and a 2026-12-18 run also quit back to the stock UI ([crosspoint-kindle#10](https://github.com/chamnit/crosspoint-kindle/issues/10)). Same reader family as the X4C, so it is worth knowing before flashing.

Use the [performance protocol](reading-performance.md) and the [first reading experiment](coding-career-handbook.md). Match text, font size and refresh mode where possible; note device screen sizes, page counts and format conversions. Do not equate different refresh quality or battery capacities. Compare practical reading experience as well as timings. If a metric is unavailable, mark N/A rather than estimating.

Record firmware versions and hardware revisions. Keep the stock baselines before changing either device.
