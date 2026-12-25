//! The symbol in the top bar: open Alcove, or quit it completely. Spoken straight over D-Bus (StatusNotifierItem and its menu), so nothing
//! more has to be installed. Only answers when asked. Where the desktop has no place for such symbols, nothing happens.
use crate::{window::Alcove, words::t};
use gtk::{gio, glib, prelude::*};
use std::{collections::HashMap, rc::{Rc, Weak}};

const ITEM: &str = "<node><interface name='org.kde.StatusNotifierItem'><property name='Category' type='s' access='read'/><property name='Id' type='s' access='read'/><property name='Title' type='s' access='read'/><property name='Status' type='s' access='read'/><property name='IconName' type='s' access='read'/><property name='ToolTip' type='(sa(iiay)ss)' access='read'/><property name='ItemIsMenu' type='b' access='read'/><property name='Menu' type='o' access='read'/>\
<method name='Activate'><arg type='i' direction='in'/><arg type='i' direction='in'/></method><method name='SecondaryActivate'><arg type='i' direction='in'/><arg type='i' direction='in'/></method><method name='ContextMenu'><arg type='i' direction='in'/><arg type='i' direction='in'/></method><method name='Scroll'><arg type='i' direction='in'/><arg type='s' direction='in'/></method><signal name='NewIcon'/><signal name='NewStatus'><arg type='s'/></signal></interface>\
<interface name='com.canonical.dbusmenu'><property name='Version' type='u' access='read'/><property name='Status' type='s' access='read'/><property name='TextDirection' type='s' access='read'/><property name='IconThemePath' type='as' access='read'/>\
<method name='GetLayout'><arg type='i' direction='in'/><arg type='i' direction='in'/><arg type='as' direction='in'/><arg type='u' direction='out'/><arg type='(ia{sv}av)' direction='out'/></method><method name='GetGroupProperties'><arg type='ai' direction='in'/><arg type='as' direction='in'/><arg type='a(ia{sv})' direction='out'/></method><method name='GetProperty'><arg type='i' direction='in'/><arg type='s' direction='in'/><arg type='v' direction='out'/></method>\
<method name='Event'><arg type='i' direction='in'/><arg type='s' direction='in'/><arg type='v' direction='in'/><arg type='u' direction='in'/></method><method name='EventGroup'><arg type='a(isvu)' direction='in'/><arg type='ai' direction='out'/></method><method name='AboutToShow'><arg type='i' direction='in'/><arg type='b' direction='out'/></method><method name='AboutToShowGroup'><arg type='ai' direction='in'/><arg type='ai' direction='out'/><arg type='ai' direction='out'/></method><signal name='LayoutUpdated'><arg type='u'/><arg type='i'/></signal></interface></node>";
const WATCHER: &str = "org.kde.StatusNotifierWatcher";
type Row = HashMap<String, glib::Variant>;

/// 0 is the menu itself, 1 opens, 2 is a line, 3 quits.
fn row(id: i32) -> Row {
    let one = |k: &str, v: glib::Variant| Row::from([(k.to_string(), v)]);
    match id { 0 => one("children-display", "submenu".to_variant()), 2 => one("type", "separator".to_variant()), _ => one("label", t(if id == 1 { "Open Alcove" } else { "Quit" }).to_variant()) }
}
fn clicked(w: &Weak<Alcove>, id: i32) {
    let w = w.clone(); glib::idle_add_local_once(move || if let Some(w) = w.upgrade() { match id { 1 => w.win.present(), 3 => w.quit(), _ => {} } });          // answered first, done after
}
fn call(w: &Weak<Alcove>, what: &str, a: &glib::Variant) -> Option<glib::Variant> {
    let arg = |i: usize| (a.n_children() > i).then(|| a.child_value(i));
    match what {
        "Activate" | "SecondaryActivate" => { clicked(w, 1); None }
        "GetLayout" => {
            let of = arg(0)?.get::<i32>()?; let of = if (0..=3).contains(&of) { of } else { 0 };
            let kids: Vec<glib::Variant> = if of == 0 { (1..=3).map(|i| (i, row(i), Vec::<glib::Variant>::new()).to_variant()).collect() } else { vec![] };
            Some((1u32, (of, row(of), kids)).to_variant())
        }
        "GetGroupProperties" => { let ids = arg(0)?.get::<Vec<i32>>()?; Some((((0..=3).filter(|i| ids.is_empty() || ids.contains(i)).map(|i| (i, row(i))).collect::<Vec<_>>()),).to_variant()) }
        "GetProperty" => { let v = row(arg(0)?.get::<i32>()?).remove(arg(1)?.str()?).unwrap_or_else(|| "".to_variant()); Some(glib::Variant::tuple_from_iter([glib::Variant::from_variant(&v)])) }
        "Event" => { if arg(1)?.str() == Some("clicked") { clicked(w, arg(0)?.get()?) } None }
        "EventGroup" => { for e in arg(0)?.iter() { if e.child_value(1).str() == Some("clicked") { clicked(w, e.child_value(0).get()?) } } Some((Vec::<i32>::new(),).to_variant()) }
        "AboutToShow" => Some((false,).to_variant()),
        "AboutToShowGroup" => Some((Vec::<i32>::new(), Vec::<i32>::new()).to_variant()),
        _ => None,
    }
}
fn tell(what: &str, menu: bool) -> glib::Variant {
    const ICON: &str = "io.github.dazfasta.Alcove-symbolic";
    match what {
        "Version" => 3u32.to_variant(), "TextDirection" => "ltr".to_variant(), "IconThemePath" => Vec::<String>::new().to_variant(), "Status" => if menu { "normal" } else { "Active" }.to_variant(), "Category" => "Communications".to_variant(),
        "Id" => "alcove".to_variant(), "IconName" => ICON.to_variant(), "ItemIsMenu" => false.to_variant(), "Menu" => glib::variant::ObjectPath::try_from("/MenuBar").expect("a path").to_variant(), "ToolTip" => (ICON, Vec::<(i32, i32, Vec<u8>)>::new(), "Alcove", "").to_variant(), _ => "Alcove".to_variant(),
    }
}

pub fn show(w: &Rc<Alcove>) {
    let w = Rc::downgrade(w);
    gio::bus_get(gio::BusType::Session, gio::Cancellable::NONE, move |bus| {
        let (Ok(bus), Ok(node)) = (bus, gio::DBusNodeInfo::for_xml(ITEM)) else { return };
        for (path, name) in [("/StatusNotifierItem", "org.kde.StatusNotifierItem"), ("/MenuBar", "com.canonical.dbusmenu")] {
            let Some(i) = node.lookup_interface(name) else { return }; let w = w.clone(); let menu = path == "/MenuBar";
            if bus.register_object(path, &i).method_call(move |_, _, _, _, what, a, back| back.return_value(call(&w, what, &a).as_ref())).property(move |_, _, _, _, what| tell(what, menu)).build().is_err() { return }
        }
        // the place for symbols may come later, or start again
        gio::bus_watch_name_on_connection(&bus, WATCHER, gio::BusNameWatcherFlags::NONE, |bus, _, _| {
            let me = bus.unique_name().map(|n| n.to_string()).unwrap_or_default();
            bus.call(Some(WATCHER), "/StatusNotifierWatcher", WATCHER, "RegisterStatusNotifierItem", Some(&(me,).to_variant()), None, gio::DBusCallFlags::NONE, -1, gio::Cancellable::NONE, |_| {});
        }, |_, _| {});
    });
}
