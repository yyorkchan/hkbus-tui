# Rust for a terminal-first bus board

The product narrowed from a macOS desktop widget to a terminal tool, which removed the
web UI and the reason to be near the JavaScript ecosystem. We chose Rust so the shipped
artefact is a single dependency-free binary that starts in milliseconds, installs with
`cargo install` or a GitHub release tarball, and never asks the user to install a runtime.
The TypeScript option was faster for us to write and would have reached a bigger
contributor pool, but it makes every user pay for Node and the squashable dependency tree.

**Considered options**: TypeScript on Node (fastest to build, `npx` install, Node ≥22
already present on the development machine, no toolchain install), Go + bubbletea
(single binary too, but a new language for the maintainer and a smaller ecosystem here).
