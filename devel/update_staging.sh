#! /usr/bin/bash

# Update staging packages in OBS for a Git branch, mimicking GitHub Actions CI.
# Run this script with your own osc credentials when CI cannot submit automatically.

set -euo pipefail

# Ensure diff tools and pagers run non-interactively without pausing
export PAGER=cat
export GIT_PAGER=cat

usage() {
  echo "Usage: $0 [branch] [package...]"
  echo
  echo "Updates staging OBS packages for the given Git branch (default: current branch)."
  echo "Optionally specify packages (default: all 5 packages)."
  echo "Environment variable OBS_PROJECT overrides the target OBS project."
  echo
  echo "Available packages:"
  echo "  agama, agama-installer, agama-products, agama-web-ui, rubygem-agama-yast"
}

if [ "${1:-}" = "-h" ] || [ "${1:-}" = "--help" ]; then
  usage
  exit 0
fi

ROOT_DIR=$(git rev-parse --show-toplevel)
cd "$ROOT_DIR"

BRANCH="${1:-$(git rev-parse --abbrev-ref HEAD)}"
[ $# -gt 0 ] && shift
PACKAGES=("$@")
if [ ${#PACKAGES[@]} -eq 0 ]; then
  PACKAGES=(agama agama-installer agama-products agama-web-ui rubygem-agama-yast)
fi

# Determine target OBS project
PROJECT="${OBS_PROJECT:-}"
if [ -z "$PROJECT" ] && command -v gh > /dev/null 2>&1; then
  projects=$(gh variable get OBS_PROJECTS 2> /dev/null || true)
  if [ -n "$projects" ]; then
    PROJECT=$(echo "$projects" | sed -n "s/.*\"$BRANCH\" *: *\"\([^\"]*\)\".*/\1/p")
  fi
fi

if [ -z "$PROJECT" ]; then
  repo_slug=$(git config --get remote.origin.url 2> /dev/null | sed -e 's#^git@github.com:#https://github.com/#' -e 's#\.git$##' -e 's#https://github.com/##')
  if [ "$repo_slug" = "agama-project/agama" ]; then
    if [ "$BRANCH" = "master" ]; then
      PROJECT="systemsmanagement:Agama:Devel"
    else
      PROJECT="systemsmanagement:Agama:branches:${BRANCH}"
    fi
  else
    osc_user=$(osc user 2> /dev/null | sed "s/^\([^:]*\):.*$/\1/" || true)
    PROJECT="home:${osc_user}:Agama:branches:${BRANCH}"
  fi
fi

echo "Git branch:  $BRANCH"
echo "OBS project: $PROJECT"
echo "Packages:    ${PACKAGES[*]}"
echo

REPO_URL=$(git config --get remote.origin.url 2> /dev/null | sed -e 's#^git@github.com:#https://github.com/#' -e 's#\.git$##')
REPO_URL="${REPO_URL}.git"

# shortcut: obs_scm fetches from remote git repository, so branch changes must be pushed before running
# shortcut: live and service packaging build local files from the working tree rather than checking out a clean git branch; upgrade if local dirty tree causes packaging discrepancies

update_service_pkg() {
  local pkg="$1"
  local sfile="$2"
  echo "Updating $pkg in $PROJECT..."
  local tmp
  tmp=$(mktemp -d)
  (
    cd "$tmp"
    osc co "$PROJECT" "$pkg"
    cd "$PROJECT/$pkg"

    sed -e "s#<param name=\"revision\">.*</param>#<param name=\"revision\">$BRANCH</param>#" \
      -e "s#<param name=\"url\">.*</param>#<param name=\"url\">$REPO_URL</param>#" \
      "$ROOT_DIR/$sfile" > _service

    if [ -z "$(git -C "$ROOT_DIR" tag -l)" ]; then
      sed -i -e 's#<param name="versionformat">.*</param>##' _service
    fi

    osc service manualrun
    rm -vf -- *.tgz
    osc addremove
    osc diff || true
    osc status
    if [ -n "$(osc status)" ]; then
      local version commit
      version=$(sed -e '/^version:/!d' -e 's/version: *\(.*\)/\1/' agama.obsinfo 2> /dev/null || true)
      commit=$(sed -e '/^commit:/!d' -e 's/commit: *\(.*\)/\1/' agama.obsinfo 2> /dev/null || true)
      osc commit -m "Updated to ${version:-$BRANCH} (${commit:-HEAD})"
    else
      echo "No changes for $pkg"
    fi
  )
  rm -rf "$tmp"
}

update_live_pkg() {
  echo "Updating agama-installer in $PROJECT..."
  (
    cd "$ROOT_DIR/live"
    rm -rf dist
    osc co -o dist "$PROJECT" agama-installer
    make clean && make
    cd dist
    osc addremove
    osc diff || true
    osc status
    if [ -n "$(osc status)" ]; then
      osc commit -m "Updated to Agama $(git -C "$ROOT_DIR" rev-parse HEAD)"
    else
      echo "No changes for agama-installer"
    fi
  )
  rm -rf "$ROOT_DIR/live/dist"
}

update_ruby_pkg() {
  echo "Updating rubygem-agama-yast in $PROJECT..."
  (
    cd "$ROOT_DIR/service"
    SKIP_OSC_BUILD=1 OBS_PROJECT="$PROJECT" rake osc:commit
  )
}

for pkg in "${PACKAGES[@]}"; do
  case "$pkg" in
    agama)
      update_service_pkg "agama" "rust/package/_service"
      ;;
    agama-products)
      update_service_pkg "agama-products" "products.d/_service"
      ;;
    agama-web-ui)
      update_service_pkg "agama-web-ui" "web/package/_service"
      ;;
    agama-installer)
      update_live_pkg
      ;;
    rubygem-agama-yast)
      update_ruby_pkg
      ;;
    *)
      echo "Warning: Unknown package '$pkg', skipping" >&2
      ;;
  esac
done

echo "Done."
