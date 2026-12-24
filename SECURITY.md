# Security

## Supported versions

Only the [latest release](https://github.com/JaiPasDBlaZz/BananaDeck/releases/latest) gets security
fixes. Please check that the problem is still there with it before you report it.

## Reporting a vulnerability

**Please do not open a public issue.** Report it privately on GitHub: **Security ▸ Report a
vulnerability** on this repository, or
[open the form](https://github.com/JaiPasDBlaZz/BananaDeck/security/advisories/new). Only you and the
maintainer can read the report.

Please include:

- what an attacker can do, and what they need first (a web page you open, a file, access to the
  network…);
- the steps to reproduce it, or a proof of concept;
- your system and the versions of Blender, of the add-on and of the plugin.

This is a project made in free time by one person: there is no guaranteed delay and no reward. You
get an answer in the report, and credit in the release notes if you want it.

## What to report where

This repository is the Stream Deck plugin and the Blender side of BananaDeck, with the **Install
everything** installer. The server in Blender and its protections are in
[BlueBerry](https://github.com/JaiPasDBlaZz/BlueBerry/blob/main/SECURITY.md). If you are not
sure, report it here: it will be moved.

**Known limit:** **Install everything** does not check the plugin it downloads yet. This is listed
under “Planned” in the [CHANGELOG](CHANGELOG.md).

**By design, not a vulnerability:**

- A **Run custom script** key runs a Python file with your rights. Only run the scripts you trust.
- Programs running on your computer can talk to the bridge: they already have access to your files.
