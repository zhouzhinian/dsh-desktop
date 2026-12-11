%global debug_package %{nil}
%global _hardened_build 1

Name:           dsh-desktop
Version:        0.1.1
Release:        1%{?dist}
Summary:        DeepSeek Harness desktop client for Linux
License:        MIT
URL:            https://github.com/zhouzhinian/dsh-desktop
Source0:        dsh-desktop
Source1:        dsh-desktop.desktop.in
Source2:        dsh-desktop.svg
Source3:        LICENSE
Source4:        README.md
BuildArch:      x86_64
AutoReqProv:    no

Requires:       webkit2gtk4.1 >= 2.40
Requires:       gtk3 >= 3.24
Requires:       hicolor-icon-theme
Recommends:     nodejs

%description
DeepSeek Harness Desktop for Linux runs the official DeepSeek Harness
Web UI inside a native, borderless WebKitGTK window.

The Rust shell starts the local `dsh web` server, loads the authenticated
official UI, and stops the server when the window closes. Plugins,
automation, terminals, previews, uploads, drag and drop, IME and themes
are provided by the official DSH frontend.

The `dsh` CLI (usually installed with npm/npx) is required at runtime.

%prep

%build

%install
install -d %{buildroot}%{_bindir}
install -m 0755 %{SOURCE0} %{buildroot}%{_bindir}/dsh-desktop

install -d %{buildroot}%{_datadir}/applications
sed 's|@EXEC@|%{_bindir}/dsh-desktop|g' %{SOURCE1} \
    > %{buildroot}%{_datadir}/applications/dsh-desktop.desktop
chmod 0644 %{buildroot}%{_datadir}/applications/dsh-desktop.desktop

install -d %{buildroot}%{_datadir}/icons/hicolor/scalable/apps
install -m 0644 %{SOURCE2} \
    %{buildroot}%{_datadir}/icons/hicolor/scalable/apps/dsh-desktop.svg

install -d %{buildroot}%{_licensedir}/dsh-desktop
install -m 0644 %{SOURCE3} %{buildroot}%{_licensedir}/dsh-desktop/LICENSE

install -d %{buildroot}%{_docdir}/dsh-desktop
install -m 0644 %{SOURCE4} %{buildroot}%{_docdir}/dsh-desktop/README.md

%post
update-desktop-database %{_datadir}/applications &>/dev/null || :
gtk-update-icon-cache -f -t %{_datadir}/icons/hicolor &>/dev/null || :

%postun
update-desktop-database %{_datadir}/applications &>/dev/null || :
gtk-update-icon-cache -f -t %{_datadir}/icons/hicolor &>/dev/null || :

%files
%{_bindir}/dsh-desktop
%{_datadir}/applications/dsh-desktop.desktop
%{_datadir}/icons/hicolor/scalable/apps/dsh-desktop.svg
%license %{_licensedir}/dsh-desktop/LICENSE
%doc %{_docdir}/dsh-desktop/README.md

%changelog
* Sat Dec 12 2026 zhouzhinian <zhou_zhinian@163.com> - 0.1.1-1
- Initial Fedora package
