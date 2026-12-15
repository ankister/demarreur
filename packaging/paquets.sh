#!/usr/bin/env bash
# Fabrique les fichiers publiés dans une Release, à partir de target/release/demarreur :
#   dist/demarreur-<version>-fedora-<arch>.tar.gz   (binaire + installer.sh, pour ~/.local)
#   dist/demarreur-<version>-1.<fcNN>.<arch>.rpm    (paquet système, dnf install)
#   dist/SHA256SUMS
# Usage : packaging/paquets.sh <version>
set -euo pipefail
cd "$(dirname "$0")/.."
VERSION=${1:?version manquante}
ARCH=$(uname -m)
BIN=${CARGO_TARGET_DIR:-target}/release/demarreur
rm -rf dist && mkdir -p dist

# Archive binaire : même arborescence que les sources, plus le programme compilé à la racine.
NOM="demarreur-$VERSION-fedora-$ARCH"
T=$(mktemp -d)
mkdir -p "$T/$NOM/data"
install -m755 "$BIN" "$T/$NOM/demarreur"
cp installer.sh desinstaller.sh LISEZMOI.md "$T/$NOM/"
cp data/fr.antoine.Demarreur.svg data/fr.antoine.Demarreur.desktop "$T/$NOM/data/"
tar -C "$T" -czf "dist/$NOM.tar.gz" "$NOM"

# RPM
R=$(mktemp -d)
rpmbuild -bb packaging/demarreur.spec \
  --define "_topdir $R" \
  --define "version_demarreur $VERSION" \
  --define "source_demarreur $PWD" \
  --define "binaire_demarreur $PWD/$BIN"
cp "$R"/RPMS/*/*.rpm dist/

(cd dist && sha256sum -- * > SHA256SUMS)
ls -l dist
