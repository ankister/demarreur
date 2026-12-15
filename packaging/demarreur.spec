# Paquet construit à partir du binaire déjà compilé (voir packaging/paquets.sh).
Name:           demarreur
Version:        %{version_demarreur}
Release:        1%{?dist}
Summary:        Applications lancées à l'ouverture de session GNOME
License:        MIT
URL:            https://github.com/ankister/demarreur
Requires:       gtk4 libadwaita curl tar

%description
Choisir les applications lancées à l'ouverture de session GNOME et comment
chacune s'ouvre : normal, agrandi, plein écran, réduit, zone de notification.

%prep

%build

%install
install -Dm755 %{binaire_demarreur} %{buildroot}%{_bindir}/demarreur
install -Dm644 %{source_demarreur}/data/fr.antoine.Demarreur.svg \
  %{buildroot}%{_datadir}/icons/hicolor/scalable/apps/fr.antoine.Demarreur.svg
mkdir -p %{buildroot}%{_datadir}/applications
sed "s|@EXEC@|demarreur|" %{source_demarreur}/data/fr.antoine.Demarreur.desktop \
  > %{buildroot}%{_datadir}/applications/fr.antoine.Demarreur.desktop

%files
%{_bindir}/demarreur
%{_datadir}/applications/fr.antoine.Demarreur.desktop
%{_datadir}/icons/hicolor/scalable/apps/fr.antoine.Demarreur.svg
