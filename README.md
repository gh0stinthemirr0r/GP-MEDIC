# GP/MEDIC

**GlobalProtect troubleshooting for Windows · v2.0.1**

GP/MEDIC helps Windows support teams investigate GlobalProtect connection problems. Compare what the endpoint reports with the log timeline, look up a symptom in the bundled release notes, and record what changed after a fix.

**[Download for Windows x64](https://github.com/gh0stinthemirr0r/GP-MEDIC/releases/latest)** · [Field guide](docs/RELEASE-RESEARCH.md) · [Validation plan](docs/VALIDATION.md) · [MIT license](LICENSE)

![GP/MEDIC overview with the explicitly selected sample dataset](docs/overview.png)

## Install or run

Choose one option from [Releases](https://github.com/gh0stinthemirr0r/GP-MEDIC/releases). All require 64-bit Windows and the Microsoft Edge WebView2 Runtime. The desktop app can review sample data or imported logs without GlobalProtect installed. Live VPN diagnostics require the managed client.

| Download | When to use it |
| --- | --- |
| [GP-Medic.exe](https://github.com/gh0stinthemirr0r/GP-MEDIC/releases/download/v2.0.1/GP-Medic.exe) | Run the standalone executable without installing. It still writes local app data to the Windows user profile. |
| [Windows setup](https://github.com/gh0stinthemirr0r/GP-MEDIC/releases/download/v2.0.1/GP-Medic_2.0.1_x64-setup.exe) | Use the interactive, per-machine installer. Administrator approval may be required. |
| [Windows Installer package](https://github.com/gh0stinthemirr0r/GP-MEDIC/releases/download/v2.0.1/GP-Medic_2.0.1_x64_en-US.msi) | Evaluate the MSI for managed deployment. |
| [Complete ZIP](https://github.com/gh0stinthemirr0r/GP-MEDIC/releases/download/v2.0.1/GP-Medic_2.0.1_x64.zip) | Extract the binaries, field guide, license files and synthetic examples together. |

The binaries are **unsigned**. Before use, compare the file's SHA-256 digest with [SHA256SUMS](https://github.com/gh0stinthemirr0r/GP-MEDIC/releases/download/v2.0.1/SHA256SUMS) from the same release. A checksum verifies the bytes and does not provide publisher authentication. Follow your organization's software approval process. Validate live connectivity, elevated capture, installation and upgrades in a controlled pilot before deploying.

```powershell
Get-FileHash -Algorithm SHA256 -LiteralPath .\GP-Medic.exe
```

## Try it without a VPN

Open the source menu at the top right and choose **Sample data**. Open **Diagnostics → Attention** and expand **DNS resolution** to see which event raised the warning. Open **GPC-24835** to review a separate routing symptom, its documented scope and the recovery checklist. All screenshots use synthetic data.

| Inspect supporting events | Review a possible release match |
| --- | --- |
| [![Diagnostics with DNS and split-routing warnings](docs/diagnostics.png)](docs/diagnostics.png) | [![Issue GPC-24835 with test, resolution and recovery steps](docs/playbook.png)](docs/playbook.png) |

To practice importing a case, select both text files in [tests/fixtures](tests/fixtures), enter `6.3.3-711`, and choose **Import and analyze**. The import should reproduce the routing lead. Use **Ctrl+K** to find a tool, screen or issue by ID.

## Start an investigation

1. Open the Windows app for a live view. For a support archive, unpack the text logs, open the data source menu and select **Import and analyze**. Enter the build from GlobalProtect About, including its suffix if available. Browser mode starts with **Sample data** and can analyze imported logs locally.
2. Choose **Run diagnostics**. The live view evaluates seven endpoint checks and thirteen log signal groups. An import evaluates log evidence only. Expand a warning to inspect the relevant events, suggested next steps and retest.
3. Use **Issue library** to compare a symptom or GPC identifier against the release notes. A manual build overrides the detected build for comparison until cleared. Track the checks performed and mark recovery only after retesting. The catalog is bundled with the app and can become outdated.
4. Under **Network tools**, select an approved test and destination. Results are collected on demand. Compare the previous result for the same target. Keep authentication, certificate validation, HIP and network enforcement policies in place.
5. Use **Sessions** for a ticket, notes, diagnostic snapshots and optional live recording. After a change, refresh the evidence and run the same checks again. **Changed** compares check states against the previous run in the same source. Log warnings reflect the loaded history and may include older failures.
6. Choose **Export report** for a previewable text or JSON summary. Confirm its contents before sharing. Detailed technical reports and full session exports can contain sensitive data.

See the [release research and field guide](docs/RELEASE-RESEARCH.md) for 53 distinct Windows-relevant issues across 20 releases on the 6.2, 6.3 and 6.4 lines. The guide includes source links, test methods, mitigation options, and recovery criteria. The [operator validation plan](docs/VALIDATION.md) covers rollout testing and data handling.

## Interpreting results

| Observation | Interpretation |
| --- | --- |
| Connected | Windows reports service and active tunnel evidence. This alone cannot confirm access to an application. |
| Unknown or unmeasured | A required sample is absent, unavailable or contradictory. Review **View details** for the available evidence. |
| Passed log check | The bounded event window contains no matching signal for that group. |
| Possible release match | A log phrase and the supplied branch and build warrant review. Confirm scope, timing and prerequisites before choosing a change. |
| Known in / fixed in | The vendor documented the issue or correction for this release. The earlier affected range may be unknown. |
| Connection history | The connected percentage of observed known states over a rolling 15 minutes after the first connection. Sleep, downtime and unknown samples can create gaps. |

A version comparison cannot establish a root cause. Numeric build aliases are explicit in [version.ts](src/lib/intelligence/version.ts). Branches are independent. Use the exact build because Windows can display a truncated version. Verify releases with your account team, particularly for FIPS deployments and the 6.4.1 innovation release.

## What runs on the endpoint

- The Windows app polls service and adapter state, follows local log files and records passive tunnel availability. The dashboard sends no automatic pings to external hosts.
- Destination tests include ICMP latency, IPv4 DNS resolution, Windows TLS name and chain validation on port 443, and IPv4 path MTU. TLS revocation is untested. DNS differences alone do not prove a leak. ICMP filtering can make latency or MTU inconclusive.
- Additional tools inspect local routes, PANGP drivers, interfaces, proxy settings, firewall and filtering platform metadata, network adapter power, Credential Guard, configured Windows Time, other VPN clients and config file metadata.
- Packet capture requires authorization and elevation. The UI requests a Windows WFP/IPsec trace for 60 seconds or 64 MB, with a separate stop watchdog. PCAPNG conversion depends on Windows tools and the ETL contents. Manually handle trace files under `%TEMP%\gp-medic-captures` according to policy.
- The desktop app keeps the existing application ID and local SQLite database under `%APPDATA%\com.cntrl.gp-medic\gp-medic.db`. It uses WAL transactions and a cross-process recording lock. Metrics are pruned after 30 days. Recorded sessions persist until deletion. The database has no application-level encryption. Browser sessions are temporary.
- A recording stores new raw GlobalProtect events and state changes. Stopping it adds a summary to the session. The analysis uses the most recent 2,000 recorded events and 2,000 transitions. The app flags interrupted recordings on the next launch. Session exports contain session fields and attachments, including any saved summary. They are not a complete copy of the raw event tables.
- File imports read up to eight files, the last 8 MiB per file, 4,096 characters per line and 5,000 events in the view. Use UTF-8 or UTF-16 LE with a BOM. Zone-free timestamps use the analyzing device's local time. Review logs from another time zone with that in mind. Live ingestion uses a 10,000-entry, 16 MiB text ring and bounded startup tails. Importing another dataset replaces view state.
- The support summary uses an allowlist. It omits raw events, ticket text, account names, hostnames, interface values and destinations. Full session and network-tool reports have a different scope. No automatic repair, registry edit, VPN policy change, telemetry upload or external issue lookup is performed.

## Build and test

Use Windows x64, Microsoft Visual Studio C++ Build Tools with the Windows SDK, WebView2, current stable MSVC Rust (1.91 or newer), and Node.js 24 with npm. Use the repository root.

```powershell
npm ci
npm run check
npm test
npm run benchmark
npm run build
npm run test:e2e
cargo test --locked --manifest-path src-tauri/Cargo.toml --lib
npm run tauri -- dev
```

The Playwright suite uses Edge on Windows and Chromium elsewhere. Set `GP_CHROMIUM` to a compatible Chromium executable to override it. On an authorized Windows test machine include the local Event Log and route inventory checks with `cargo test --locked --manifest-path src-tauri/Cargo.toml --lib -- --include-ignored`.

An optional [Windows verification workflow](docs/workflows/verify.yml) is supplied as an inactive template. Repository maintainers with workflow permission can review it and copy it to `.github/workflows/verify.yml` to enable manual and pull request runs.

The benchmark checks a synthetic 5,000-event log against the bundled issue library and reports median and maximum elapsed time over ten iterations after warm-up. Use the same machine and workload to compare builds. This measures parsing, sorting, check evaluation and matching. It excludes file access, UI rendering and network latency.

`npm run dev` starts a browser-only Vite workspace. The Windows build helper uses a temporary directory junction for paths containing a literal #. `npm run tauri -- build` builds the desktop binary and requests MSI and NSIS installers in `src-tauri/target/release/bundle`. Filesystem names use `GP-Medic` because the slash is a reserved path separator. Sign and pilot release artifacts through your organization's distribution process.

After a successful x64 build, run `./scripts/Stage-Release.ps1` to assemble the executable, installers, operator documentation, synthetic logs and SHA-256 manifest under `dist/`. The script also creates a ZIP archive and prints its digest. Use a clean output directory for each build. The manifest checks file integrity and does not authenticate the publisher.

## Maintenance

The single-window app uses Svelte 5, TypeScript, Vite, Tauri 2, Rust and SQLite. [Workspace state](src/lib/workspace.svelte.ts) separates live, imported and sample data. The [intelligence modules](src/lib/intelligence) implement parsing, triage, build matching and reporting. [Native diagnostics](src-tauri/src/diagnostics) use bounded local workers. [Services](src-tauri/src/services) manage monitoring, storage and exports. Refresh the sample screenshots after a frontend build with `node scripts/screenshots.mjs`.

Update [catalog.json](src/lib/intelligence/catalog.json) from direct vendor release pages. Include a documented scope, test, response and verification step. Only add a build alias after verifying the desktop release title. Add a regression case to [the intelligence suite](tests/intelligence.test.mjs).

The globe is generated locally from [Natural Earth land boundaries distributed by world-atlas](https://github.com/topojson/world-atlas) with `node scripts/globe.mjs`. Inter and JetBrains Mono are distributed with their font licenses. The PDF fonts come from [Inter 4.1](https://rsms.me/inter/download/). Icons use Lucide.

## Report a problem

Use [GitHub Issues](https://github.com/gh0stinthemirr0r/GP-MEDIC/issues) for reproducible GP/MEDIC bugs. Include the app version, Windows version, client build, data source, expected behavior and sanitized reproduction steps. Use synthetic examples whenever possible. Never attach raw logs, session databases, support bundles, trace files, internal destinations or credentials to a public issue.

GP/MEDIC is an independent diagnostic utility by Aaron Stovall, distributed under the [MIT license](LICENSE). GlobalProtect is a trademark of Palo Alto Networks. This project is unaffiliated with Palo Alto Networks.
