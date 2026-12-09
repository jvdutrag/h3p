#!/usr/bin/env bash
# Builds the Linux release files from a native release binary:
# a .tar.gz, a .deb (Debian and Ubuntu) and an .rpm (Fedora).
# Shared libraries that the binary opens itself (fontconfig, X11, GL, xkbcommon)
# are not visible to dpkg-shlibdeps, so they are added on top of the linked ones.
set -euo pipefail
cd "$(dirname "$0")/../.."

bin="${1:?path to the h3p binary}"
bin_abs=$(realpath "$bin")
version=$(python3 packaging/release_meta.py version)
rpm_version=${version//-/\~}
triple=$(rustc -vV | sed -n 's/^host: //p')
cpu=$(uname -m)
deb_arch=$(dpkg --print-architecture)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
mkdir -p dist

echo "linked libraries:"
ldd "$bin"
if ldd "$bin" | grep -q "not found"; then
  echo "the binary is missing shared libraries on this system" >&2
  exit 1
fi

notices="$work/THIRD-PARTY-NOTICES.txt"
python3 packaging/release_meta.py notices "$triple" >"$notices"

bundle="H3P-${version}-linux-${cpu}"
mkdir -p "dist/$bundle"
cp "$bin" "dist/$bundle/h3p"
chmod 755 "dist/$bundle/h3p"
cp LICENSE "$notices" packaging/linux/h3p.desktop assets/icon-256.png "dist/$bundle/"
tar -czf "dist/${bundle}.tar.gz" -C dist "$bundle"
rm -rf "dist/$bundle"

mkdir -p "$work/shlibs/debian"
printf 'Source: h3p\n\nPackage: h3p\nArchitecture: %s\n' "$deb_arch" >"$work/shlibs/debian/control"
shlibs=$(cd "$work/shlibs" && dpkg-shlibdeps -O "$bin_abs" | sed -n 's/^shlibs:Depends=//p')
manual="bluez, libfontconfig1, libxkbcommon0, libx11-6, libxcursor1, libxrandr2, libxi6, libgl1"
if [ -n "$shlibs" ]; then
  depends="${shlibs}, ${manual}"
else
  depends="${manual}"
fi

root="$work/deb"
mkdir -p "$root/DEBIAN" "$root/usr/bin" "$root/usr/share/applications" "$root/usr/share/icons/hicolor/256x256/apps" "$root/usr/share/doc/h3p"
install -m 755 "$bin" "$root/usr/bin/h3p"
install -m 644 packaging/linux/h3p.desktop "$root/usr/share/applications/h3p.desktop"
install -m 644 assets/icon-256.png "$root/usr/share/icons/hicolor/256x256/apps/h3p.png"
install -m 644 LICENSE "$root/usr/share/doc/h3p/copyright"
install -m 644 "$notices" "$root/usr/share/doc/h3p/THIRD-PARTY-NOTICES.txt"
installed_size=$(du -sk "$root/usr" | cut -f1)
homepage=""
if [ -n "${GITHUB_REPOSITORY:-}" ]; then
  homepage="Homepage: ${GITHUB_SERVER_URL}/${GITHUB_REPOSITORY}"$'\n'
fi
cat >"$root/DEBIAN/control" <<EOF
Package: h3p
Version: ${version}-1
Section: sound
Priority: optional
Architecture: ${deb_arch}
Maintainer: H3P contributors <h3p@users.noreply.github.com>
Installed-Size: ${installed_size}
Depends: ${depends}
${homepage}Description: Configure QCY H3 Pro headphones
 Desktop app for ANC, equalization, keys and other settings over Bluetooth Low Energy.
 The corresponding source is the GitHub tag v${version}.
EOF
if command -v desktop-file-validate >/dev/null; then
  desktop-file-validate "$root/usr/share/applications/h3p.desktop"
fi
dpkg-deb --root-owner-group --build "$root" "dist/h3p_${version}-1_${deb_arch}.deb"

stage="$work/stage"
mkdir -p "$stage"
install -m 755 "$bin" "$stage/h3p"
install -m 644 packaging/linux/h3p.desktop "$stage/h3p.desktop"
install -m 644 assets/icon-256.png "$stage/h3p.png"
install -m 644 LICENSE "$stage/LICENSE"
install -m 644 "$notices" "$stage/THIRD-PARTY-NOTICES.txt"
url_line=""
if [ -n "${GITHUB_REPOSITORY:-}" ]; then
  url_line="URL: ${GITHUB_SERVER_URL}/${GITHUB_REPOSITORY}"$'\n'
fi
cat >"$work/h3p.spec" <<EOF
Name: h3p
Version: ${rpm_version}
Release: 1
Summary: Configure QCY H3 Pro headphones
License: GPLv3
${url_line}BuildArch: ${cpu}
Requires: bluez
Requires: fontconfig
Requires: libxkbcommon
Requires: libX11
Requires: libXcursor
Requires: libXrandr
Requires: libXi
Requires: libglvnd-glx

%global debug_package %{nil}
%define _build_id_links none
%define __os_install_post %{nil}

%description
Desktop app for configuring QCY H3 Pro headphones over Bluetooth Low Energy.
The corresponding source is the GitHub tag v${version}.

%prep
%build
%install
rm -rf %{buildroot}
mkdir -p %{buildroot}/usr/bin
mkdir -p %{buildroot}/usr/share/applications
mkdir -p %{buildroot}/usr/share/icons/hicolor/256x256/apps
mkdir -p %{buildroot}/usr/share/doc/h3p
install -m 755 ${stage}/h3p %{buildroot}/usr/bin/h3p
install -m 644 ${stage}/h3p.desktop %{buildroot}/usr/share/applications/h3p.desktop
install -m 644 ${stage}/h3p.png %{buildroot}/usr/share/icons/hicolor/256x256/apps/h3p.png
install -m 644 ${stage}/LICENSE %{buildroot}/usr/share/doc/h3p/LICENSE
install -m 644 ${stage}/THIRD-PARTY-NOTICES.txt %{buildroot}/usr/share/doc/h3p/THIRD-PARTY-NOTICES.txt

%files
/usr/bin/h3p
/usr/share/applications/h3p.desktop
/usr/share/icons/hicolor/256x256/apps/h3p.png
/usr/share/doc/h3p/LICENSE
/usr/share/doc/h3p/THIRD-PARTY-NOTICES.txt

%changelog
* $(LC_ALL=C date "+%a %b %e %Y") H3P contributors <h3p@users.noreply.github.com> - ${rpm_version}-1
- Release build of v${version}.
EOF
top="$work/rpmbuild"
mkdir -p "$top"
rpmbuild --define "_topdir $top" -bb "$work/h3p.spec"
mv "$top/RPMS/${cpu}/"*.rpm "dist/"
echo "OK: dist/${bundle}.tar.gz dist/h3p_${version}-1_${deb_arch}.deb dist/h3p-${rpm_version}-1.${cpu}.rpm"
