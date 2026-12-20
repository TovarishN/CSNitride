#!/usr/bin/env bash
# Build the local checkout before launching a development LSP session.
set -euo pipefail

mode=${1:-lsp}
case "$mode" in
    lsp|syntax-lsp|status) ;;
    *) printf 'Usage: %s [lsp|syntax-lsp|status]\n' "$0" >&2; exit 2 ;;
esac
if [[ $# -gt 1 ]]; then
    printf 'Usage: %s [lsp|syntax-lsp|status]\n' "$0" >&2
    exit 2
fi

root=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd -P)
workspace=$(pwd -P)
state="$root/target/dev-server"
mkdir -p "$state"
session=$(mktemp -d "$state/session.XXXXXX")
trap 'rm -rf -- "$session"' EXIT

process_start() {
    local process_state
    process_state=$(ps -p "$1" -o state= 2>/dev/null) || return 1
    [[ "$process_state" != *Z* ]] || return 1
    ps -p "$1" -o lstart= 2>/dev/null
}

if ! process_start "$$" >/dev/null; then
    printf 'Cannot inspect local processes with ps.\n' >&2
    exit 2
fi

read_session() {
    {
        IFS= read -r pid &&
        IFS= read -r started &&
        IFS= read -r running &&
        IFS= read -r directory
    } < "$1" && [[ "$pid" =~ ^[0-9]+$ ]]
}

# Remove completed sessions. Missing receipts belong to builds that may
# still be preparing their artifacts.
for receipt in "$state"/session.*/running; do
    [[ -f "$receipt" ]] && read_session "$receipt" || continue
    if [[ $(process_start "$pid") != "$started" ]]; then
        rm -rf -- "${receipt%/running}"
    fi
done

digest() {
    if command -v sha256sum >/dev/null; then
        sha256sum "$@"
    else
        shasum -a 256 "$@"
    fi
}

(
    cd -- "$root"
    cargo build --release -p csnitride --target-dir "$root/target"
    cp "$root/target/release/csnitride" "$session/csnitride"
    dotnet publish crates/csnitride-roslyn/CSNitride.Roslyn.csproj \
        -c Release --disable-build-servers -o "$session/roslyn"
) >&2

# Digest the actual artifacts, including managed dependencies, without
# incorporating their temporary directory or file timestamps.
fingerprint=$(
    cd -- "$session"
    {
        digest csnitride
        find roslyn -type f -print | LC_ALL=C sort | while IFS= read -r file; do
            digest "$file"
        done
    } | digest | cut -d ' ' -f 1
)
version=$("$session/csnitride" --version)

if [[ "$mode" == status ]]; then
    printf '%s built from %s\nBuild %s\n' "$version" "$root" "$fingerprint"
    found=0
    stale=0
    for receipt in "$state"/session.*/running; do
        [[ -f "$receipt" ]] && read_session "$receipt" || continue
        [[ $(process_start "$pid") == "$started" ]] || continue
        found=1
        if [[ "$running" == "$fingerprint" ]]; then
            printf 'Current PID %s  %s\n' "$pid" "$directory"
        else
            printf 'Stale   PID %s  %s\n        Running build %s\n' "$pid" "$directory" "$running"
            stale=1
        fi
    done
    if [[ "$found" == 0 ]]; then
        printf 'No running CSNitride sessions started by this launcher.\n'
        exit 1
    fi
    exit "$stale"
fi

# Give each editor session an immutable copy. Rebuilding the checkout while
# the editor is open cannot mix an old native server with a newly built host.
unset CSNITRIDE_ROSLYN_HOST
started=$(process_start "$$")
printf '%s\n' "$$" "$started" "$fingerprint" "$workspace" > "$session/launching"
mv -- "$session/launching" "$session/running"
printf '%s development server (PID %s, build %s)\n' "$version" "$$" "$fingerprint" >&2
# Let the editor own the actual language-server process and stop it directly.
exec "$session/csnitride" "$mode"
