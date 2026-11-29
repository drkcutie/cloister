# Security policy

Cloister runs a root service, changes DNS and firewall settings, and on Android uses a VPN, accessibility access and Device Admin. Problems there matter, so please report them privately.

## Reporting

**Use GitHub's private vulnerability reporting:** go to the [Security tab](https://github.com/drkcutie/cloister/security) and choose **Report a vulnerability**. Please don't open a public issue.

Include what you did, what happened, and the platform and version (or commit).

You'll get an acknowledgement within a week. The report stays private until a fix is released, and you'll be credited in the release notes unless you'd rather not be.

## What counts

**Security issues** (report privately):

- Anything that lets a local user or app gain privileges through `cloisterd`, its IPC socket or its files.
- Reading or changing another account's data in the backend (row-level security, `public.command`).
- Leaking the Device's access token, or browsing data sent anywhere other than the configured DNS upstream.

**Enforcement bypasses** (also report privately, because a public report hands everyone the bypass):

- Ending, shortening or loosening a Block, Evening Lockdown or the Shutdown Ritual early, as a normal user, *without* it being recorded as a Breach.
- Making a Device's clock change lift enforcement.

**Known limits, not vulnerabilities** (open a normal issue if you have an idea):

- A user with root or Administrator rights can always stop the service. Desktop strictness is SelfControl-level by design (ADR 0002).
- DNS-over-HTTPS in browsers that ignore system DNS, VPNs and proxies.
- On Android without Hardcore Mode, turning off the VPN or Accessibility service. These are detected and recorded as a Breach, not prevented.

## Supported versions

Cloister is in alpha. Only the latest `main` gets fixes.
