# CI consumer checks

Run `just quality` for non-mutating repository checks and
`just test-features` for the isolated consumer checks. CI uses
project-maintained rumdl, typos and cargo-deny Actions, checksum-verified Taplo
and ShellCheck installation, and the official actionlint image. Local checks
use the same pinned tool versions specified in the workflow. CI and the local
toolchain use Rust 1.101.0. Both workspaces require Rust 1.101 or newer.

`feature-consumer` declares its own workspace and lockfile. Each feature case
runs separately with `--no-default-features --locked`, so workspace tests and
other cases cannot enable missing optional dependencies. The consumer programs
exercise public APIs and assertions rather than inspecting workflow text.

The cases cover MCP with no features, its default derive re-export, and
separate Jiff and rust_decimal integrations without derives. They check the
public schema output for primitive, derived, date/time, and Decimal types.

After intentionally changing dependencies, update both the workspace lockfile
and `feature-consumer/Cargo.lock`, then run the consumer checks again. These
checks do not replace the existing workspace tests or their doctests. Dependabot
includes both workspaces in its monthly grouped Cargo updates, preserving the
existing major-only policy.

The site job uses Dioxus CLI 0.7.12, matching the existing deployment workflow
through the pinned shared helper, and invokes the existing book, llms.txt and
static-site generators. CI checks locked metadata before the build. The shared
helper runs `dx build --package web --locked` with the site's build options.
The final drift check fails if tracked Cargo lockfiles changed. The job uses
read-only repository permissions and uploads no deployment artifacts.

The dependency gate checks advisories and sources. Its Git allowlist mirrors
the existing lockfile; it contains no advisory ignores or new license policy.
