# GP/MEDIC validation plan

Use a managed test endpoint, a controlled account, a known working comparison and an approved set of internal destinations. Keep a recovery channel available before testing connectivity changes. Preserve a backup of existing session data before upgrading. The [release matrix](RELEASE-RESEARCH.md) gives release-specific checks.

## Repeatable local fixture

1. Open **Sample data → Run diagnostics**. Expect 20 checks, 18 passed and two log warnings. The fixture represents GlobalProtect 6.3.3-711.
2. Open **GPC-24835**. Confirm that the release lead points to the domain exclusion signal. Mark one test, close the dialog, and confirm the progress indicator.
3. Change the comparison to 6.3.3-h7 in **Issue library**. Review the same diagnostic window. The old failure still appears in the logs, and the h7 correction no longer appears as a future fix.
4. Restore the original version, export a summary and check for the operator's progress. Confirm that the sample host, VPN IP and full messages are absent.
5. Import the two files under [tests/fixtures](../tests/fixtures) with build 6.3.3-711. Confirm source filtering, event order and the same release lead. The imported dataset must have no live gateway, address or latency values.
6. Open a session, attach the summary and add a note. Review report scope, then export. A browser session should disappear after page reload. A desktop session should persist until deleted.

## Windows acceptance tests

| Area | Exercise | Expected evidence |
| --- | --- | --- |
| Absent client | Start on a Windows VM without GlobalProtect. | No sample data. Client and service absence reported when inventory succeeds. Unreadable telemetry stays unmeasured. |
| Client identity | Compare About, package build, agent and service, driver and active adapter. | The status agrees with service and interface observations. Investigate conflicts and overrides. |
| Sign-in | Compare a normal login with the reported failure. Record portal and gateway stages separately. | Logs and identity-provider records line up by timestamp. The test requires no passwords or cookies in GP/MEDIC. |
| Sleep or network change | Record a session through a normal, permitted sleep and resume or Wi-Fi change. | Review session transitions, service logs and Windows events. Verify reconnect, adapter assignment, DNS, required applications and HIP receipt. |
| Name and route selection | Test a sanctioned internal name, a control name and their intended routes. | Compare resolver answers, prefix lengths, metrics and application access. Obtain traffic evidence if a leak is suspected. |
| TLS and path quality | Test the approved portal and destination, then compare a known good device. | Record trust and hostname outcomes, measured samples, jitter and loss. Do not change trust or MTU on a failed probe alone. |
| Trace lifecycle | In a dedicated lab, authorize a short trace. Stop manually, repeat through timeout and close the app during a third trace. | Check only the named capture, automatic stop and resulting ETL size. Restrict file access. Verify conversion if supported and dispose of test artifacts. |
| Recovery and concurrency | On disposable session data interrupt one recording. Start a second instance during another. | An interrupted summary is retained and an existing recording cannot be taken over. Check large-session truncation notices. |
| Packaging | Install a signed pilot build in a VM with WebView2, including a standard-user launch and upgrade from the previous app. | Verify the GP/MEDIC title and icon, existing session access, normal uninstall and rollback to the approved package. |

## Escalation and rollback

Give the assigned support team the sanitized summary, exact build, time zone, reproduction conditions and results of the working comparison. Include only approved supporting artifacts. If an approved change fails its recovery checks, follow the change owner's rollback plan. Escalate crashes, compliance restrictions, suspected traffic exposure and authentication policy conflicts to the responsible administrators.

Automated tests cover local parsing, correlation, report field selection, SQLite integrity, Windows data collection, and simulated browser-to-desktop messages. They cannot establish compatibility with every corporate policy, live gateway, credential provider, endpoint agent or Windows build.
