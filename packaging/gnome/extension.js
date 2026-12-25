// Which window belongs to the game? GNOME tells no program that by itself, so Alcove asks here. One question, one number back:
// no names, no titles, nothing at all while nobody asks.
import Gio from 'gi://Gio';
import {Extension} from 'resource:///org/gnome/shell/extensions/extension.js';

const FACE = `<node><interface name="io.github.dazfasta.Alcove.Windows">
<method name="Of"><arg type="au" direction="in" name="processes"/><arg type="s" direction="in" name="kind"/><arg type="t" direction="out" name="window"/></method>
</interface></node>`;

export default class extends Extension {
    enable() {
        this._face = Gio.DBusExportedObject.wrapJSObject(FACE, this);
        this._face.export(Gio.DBus.session, '/io/github/dazfasta/Alcove/Windows');
    }

    disable() {
        this._face.unexport();
        this._face = null;
    }

    // the biggest window of those processes, or of that kind: a game may have a small one beside it
    Of(processes, kind) {
        let best = null, most = 0;
        for (const a of global.get_window_actors()) {
            const w = a.meta_window;
            if (!processes.includes(w.get_pid()) && !(kind && w.get_wm_class() === kind))
                continue;
            const r = w.get_frame_rect();
            if (r.width * r.height > most)
                [best, most] = [w, r.width * r.height];
        }
        return best ? best.get_id() : 0;
    }
}
