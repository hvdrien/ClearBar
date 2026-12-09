# Security policy

## Supported versions

Only the latest release receives fixes.

## Reporting a vulnerability

Please **do not open a public issue** for a security problem. Use GitHub's private reporting instead: *Security* tab → *Report a vulnerability*.

Useful details: the ClearBar version, the Windows version and the steps to reproduce.

## Scope

ClearBar runs as the current user, without administrator rights, and makes no network connections. The areas where a bug could matter are:

- `clearbar_tap.dll`, which Explorer loads from the folder of `clearbar.exe`: keep both in a folder that only you can write to;
- starting with Windows, which creates or deletes the user's `ClearBar` task in the Task Scheduler;
- the Start menu shortcut, which is created or deleted in the user's own Start menu folder;
- the release files themselves (checked against the SHA-256 published with each release).
