#!/bin/bash
# Installs XTEINK Desktop from the latest GitHub release of jellydn/my-xteink.
#
#   curl -fsSL https://raw.githubusercontent.com/jellydn/my-xteink/main/install.sh | bash
#
# Options: --dry-run, --version vX.Y.Z, --dir <folder> (default ~/Applications).
# The script installs only the app. It never touches a reader.

set -euo pipefail

REPO="jellydn/my-xteink"
API="${XTEINK_RELEASE_API:-https://api.github.com/repos/$REPO/releases}"
DEST="$HOME/Applications"
VERSION=""
DRY_RUN=false

RED='\033[0;31m'
GREEN='\033[0;32m'
BLUE='\033[0;34m'
NC='\033[0m'
log_info() { echo -e "${BLUE}ℹ ${NC}$1" >&2; }
log_success() { echo -e "${GREEN}✓${NC} $1" >&2; }
log_error() { echo -e "${RED}✗${NC} $1" >&2; }

usage() {
	echo "Usage: $0 [--dry-run] [--version vX.Y.Z] [--dir <folder>]" >&2
}

while [ $# -gt 0 ]; do
	case "$1" in
	--dry-run) DRY_RUN=true ;;
	--version)
		VERSION="${2:-}"
		shift
		;;
	--dir)
		DEST="${2:-}"
		shift
		;;
	-h | --help)
		usage
		exit 0
		;;
	*)
		log_error "Unknown option: $1"
		usage
		exit 1
		;;
	esac
	shift
done

# The release has one build, for Apple silicon. An Intel Mac would get an app that cannot start.
if [ "$(uname -s)" != "Darwin" ] || [ "$(uname -m)" != "arm64" ]; then
	log_error "XTEINK Desktop runs on Apple silicon Macs only. This is $(uname -s) $(uname -m)."
	exit 1
fi
for tool in curl shasum unzip ditto; do
	command -v "$tool" >/dev/null || {
		log_error "Missing required tool: $tool"
		exit 1
	}
done

if [ -n "$VERSION" ]; then
	release_url="$API/tags/$VERSION"
else
	release_url="$API/latest"
fi
log_info "Reading $release_url"
release=$(curl -fsSL "$release_url") || {
	log_error "No release found. Check the version, or see https://github.com/$REPO/releases"
	exit 1
}
# The release has one ZIP and one SHA256SUMS.txt; the JSON has their download URLs.
asset_url() { echo "$release" | grep -o "\"browser_download_url\": *\"[^\"]*$1\"" | head -1 | sed 's/.*: *"\([^"]*\)"$/\1/'; }
zip_url=$(asset_url '-macos-arm64\.zip')
sums_url=$(asset_url 'SHA256SUMS\.txt')
if [ -z "$zip_url" ] || [ -z "$sums_url" ]; then
	log_error "The release has no macOS ZIP or SHA256SUMS.txt."
	exit 1
fi
zip_name="${zip_url##*/}"

if [ "$DRY_RUN" = true ]; then
	log_info "Dry run. Would download $zip_url"
	log_info "Would check it against $sums_url and install the app in $DEST"
	exit 0
fi

TEMP_DIR=$(mktemp -d)
trap 'rm -rf "$TEMP_DIR"' EXIT INT TERM

log_info "Downloading $zip_name"
curl -fsSL "$zip_url" -o "$TEMP_DIR/$zip_name"
curl -fsSL "$sums_url" -o "$TEMP_DIR/SHA256SUMS.txt"
# A damaged or replaced download must not be installed.
(cd "$TEMP_DIR" && grep " $zip_name\$" SHA256SUMS.txt | shasum -a 256 -c - >/dev/null) || {
	log_error "The checksum of $zip_name does not match SHA256SUMS.txt. Nothing was installed."
	exit 1
}
log_success "Checksum OK"

unzip -q "$TEMP_DIR/$zip_name" -d "$TEMP_DIR/unzipped"
app=$(find "$TEMP_DIR/unzipped" -maxdepth 2 -name '*.app' -type d | head -1)
if [ -z "$app" ]; then
	log_error "The ZIP has no .app."
	exit 1
fi
target="$DEST/$(basename "$app")"
mkdir -p "$DEST"
# Copy next to the old app first, so a full disk or a failed copy leaves the old app working.
staged="$target.new-$$"
rm -rf "$staged"
ditto "$app" "$staged" || {
	rm -rf "$staged"
	log_error "Cannot copy the app to $DEST. The installed app, if any, is unchanged."
	exit 1
}
if [ -e "$target" ]; then
	mv "$target" "$target.old-$$"
fi
mv "$staged" "$target"
rm -rf "$target.old-$$"
# The app has an ad-hoc signature, not a Developer ID. Without this, macOS refuses to open it.
xattr -dr com.apple.quarantine "$target" 2>/dev/null || true

log_success "Installed $target"
log_info "Open it with: open \"$target\""
