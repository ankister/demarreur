// Démarreur — extension compagnon.
// Sous Wayland, seule GNOME Shell peut réduire, agrandir ou mettre en plein écran
// la fenêtre d'une application. Cette extension lit les règles écrites par
// l'application Démarreur (~/.config/demarreur/regles.json) et les applique aux
// fenêtres qui s'ouvrent juste après l'ouverture de session.

import GLib from 'gi://GLib';
import Meta from 'gi://Meta';
import Shell from 'gi://Shell';
import {Extension} from 'resource:///org/gnome/shell/extensions/extension.js';

const normaliser = s => String(s).toLowerCase().replace(/\.desktop$/, '');

export default class DemarreurExtension extends Extension {
    enable() {
        this._debut = GLib.get_monotonic_time();
        this._regles = this._lireRegles();
        this._limiteMax = Math.max(0, ...this._regles.map(r => r.limite_secondes ?? 120));
        this._sources = new Set();
        this._connexions = [];
        this._idFenetre = global.display.connect('window-created',
            (_display, fenetre) => this._nouvelleFenetre(fenetre));
    }

    disable() {
        if (this._idFenetre)
            global.display.disconnect(this._idFenetre);
        this._idFenetre = 0;
        for (const [objet, id] of this._connexions) {
            try {
                objet.disconnect(id);
            } catch (_e) {
                // l'objet a déjà disparu
            }
        }
        this._connexions = [];
        for (const s of this._sources)
            GLib.source_remove(s);
        this._sources.clear();
        this._regles = [];
    }

    _lireRegles() {
        const fichier = GLib.build_filenamev([GLib.get_user_config_dir(), 'demarreur', 'regles.json']);
        try {
            const [, contenu] = GLib.file_get_contents(fichier);
            const json = JSON.parse(new TextDecoder().decode(contenu));
            return Array.isArray(json.regles) ? json.regles : [];
        } catch (_e) {
            return [];
        }
    }

    _secondesEcoulees() {
        return (GLib.get_monotonic_time() - this._debut) / 1e6;
    }

    _nouvelleFenetre(fenetre) {
        if (this._regles.length === 0 || this._secondesEcoulees() > this._limiteMax)
            return;
        // On attend la première image affichée : avant, la fenêtre ignore souvent
        // les demandes et l'application n'est pas encore identifiée.
        const acteur = fenetre.get_compositor_private();
        if (acteur) {
            const id = acteur.connect('first-frame', () => {
                acteur.disconnect(id);
                this._connexions = this._connexions.filter(([, i]) => i !== id);
                this._plusTard(fenetre, 50);
            });
            this._connexions.push([acteur, id]);
        } else {
            this._plusTard(fenetre, 300);
        }
    }

    _plusTard(fenetre, ms) {
        const source = GLib.timeout_add(GLib.PRIORITY_DEFAULT, ms, () => {
            this._sources.delete(source);
            this._appliquer(fenetre);
            return GLib.SOURCE_REMOVE;
        });
        this._sources.add(source);
    }

    _identifiants(fenetre) {
        const ids = [fenetre.get_wm_class(), fenetre.get_wm_class_instance(), fenetre.get_gtk_application_id()];
        const app = Shell.WindowTracker.get_default().get_window_app(fenetre);
        if (app)
            ids.push(app.get_id());
        return ids.filter(Boolean).map(normaliser);
    }

    _appliquer(fenetre) {
        if (!fenetre.get_compositor_private())
            return; // fenêtre déjà fermée
        if (fenetre.get_window_type() !== Meta.WindowType.NORMAL)
            return; // écran de chargement, menu, info-bulle…
        const ecoule = this._secondesEcoulees();
        const ids = this._identifiants(fenetre);
        const regle = this._regles.find(r =>
            ecoule <= (r.limite_secondes ?? 120) &&
            [r.id, r.wm_class].filter(Boolean).map(normaliser).some(c => ids.includes(c)));
        if (!regle)
            return;

        switch (regle.mode) {
        case 'reduit':
            fenetre.minimize();
            break;
        case 'agrandi':
            try {
                fenetre.maximize(Meta.MaximizeFlags.BOTH);
            } catch (_e) {
                fenetre.maximize(); // GNOME 49+ : plus d'argument
            }
            break;
        case 'plein_ecran':
            fenetre.make_fullscreen();
            break;
        }
    }
}
