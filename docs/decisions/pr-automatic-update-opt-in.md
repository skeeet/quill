# Make automatic updates opt-in

Quill's automatic updater can replace an installed build at the next
launch. Settings → System → Quill updates now defaults to off, stores the
choice across accounts, and applies it to the launch check, periodic
checks, background downloads, and installation of an already staged
release. A normal launch while opted out leaves the staged files intact.

Checking manually still shows a release without starting its download
while opted out. Explicit download and restart actions use the existing
installer and verification. The release source and signing policy stay
the same.

The GPUI Kit Settings test exercises both switch positions and manual
checking. Core tests cover missing and invalid preferences, and a staged
plan that must stay unclaimed while opted out.
