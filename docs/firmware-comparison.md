# Firmware comparison

Research checked 2026-12-16. Hands-on: CrossInk `2.1.0-4eefdc6-RC` ran on the X4 Classic on
2026-12-20 ([install record](../experiments/x4c-crossink-rc2-install.md)). Later that day the
reader went back to stock, and it now runs XT Licorice 20261218
([full flash](../experiments/x4c-stock-fullflash.md)). The rest of the table is still pending.

| Criterion | Stock | CrossPoint | CrossInk |
|---|---|---|---|
| Compatibility | Factory version not recorded. Licorice 20261124 boots after a full flash and updates itself to 20261218 | X4C builds documented upstream | Installed: `firmware-x4-classic` RC-2 boots |
| EPUB rendering | Pending | Pending | Pending |
| Navigation | Pending | Pending | Pending |
| Typography | Pending | Pending | Pending |
| Battery life | Pending | Pending | Pending |
| Recovery | Full flash of XTEINK's image works; a table-only change does not boot | Pending | Restore from a full-flash backup passed |

## Sources and limitations

- [CrossPoint releases](https://github.com/crosspoint-reader/crosspoint-reader/releases): X4 Classic-specific support and assets are documented. Check exact release, hardware revision and installation method.
- [CrossInk installation](https://crossink.dev/installation.html): explicitly lists X4 Classic. Check release-specific firmware and recovery.
- [CrossPoint discussion #3769](https://github.com/crosspoint-reader/crosspoint-reader/discussions/3769): reports restrictions on some CN/USB-locked X4 Classic units. This unit is not locked: its ROM loader answers over USB.
- Bloom: X4 Classic compatibility was not established in this research pass. Excluded from the flash candidates until upstream confirms support.

Verify the actual unit, region, firmware and recovery method before flashing. Never substitute an X4, X3 or X4 Pro image. See [flashing and recovery](flashing-and-recovery.md).
