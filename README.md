# Lumen

Lumen is a Nix-first menu and status bar built with [Quickshell](https://quickshell.org/).
It is designed for my personal Nix configuration and is developed in my free
time. Nix flakes are the intended way to consume it, though Lumen can also be
used without flakes.

This is a personal project, not a general-purpose desktop environment. Outside
of my setup, adapting it to your system may take some work.

## Design

The interface is built with Quickshell. Complex logic is implemented in Rust
binaries for performance; these binaries are required for the bar to work
properly.

## Changes and releases

Lumen uses [Changie](https://changie.dev/) for change tracking and release
notes. See the [change fragment guide](docs/changesets.md) for the project's
workflow.
