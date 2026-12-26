//! Keys that work while a game has the keyboard: push to talk, and mute. The system is asked for them, so Alcove never sees
//! any other key. Nothing of this exists until somebody turns it on.
use crate::screen::{DESK, Dict, PORTAL, ask, opts};
use gtk::{gio, gio::prelude::*, glib};
use std::rc::Rc;

const KEYS: &str = "org.freedesktop.portal.GlobalShortcuts";
/// Holds the keys for as long as it lives.
pub struct Keys { bus: gio::DBusConnection, session: String, _ears: Vec<gio::SignalSubscription> }
impl Drop for Keys { fn drop(&mut self) { self.bus.call(Some(PORTAL), &self.session, "org.freedesktop.portal.Session", "Close", None, None, gio::DBusCallFlags::NONE, 2000, gio::Cancellable::NONE, |_| ()); } }
impl Keys {
    /// The system's own window, where the keys are chosen.
    pub fn change(&self) { let a = glib::Variant::tuple_from_iter([glib::variant::ObjectPath::try_from(self.session.clone()).expect("a path").to_variant(), "".to_variant(), opts(&[])]); self.bus.call(Some(PORTAL), DESK, KEYS, "ConfigureShortcuts", Some(&a), None, gio::DBusCallFlags::NONE, -1, gio::Cancellable::NONE, |r| if let Err(e) = r { eprintln!("alcove: keys: {e}") }); }
}
/// Asks for the keys in `want` (a name of ours and what it is for). `on` hears them go down and up. Also gives what each
/// one is on, in the system's words; empty when no key is chosen for it. `other` hears when that changes later.
pub async fn bind(want: Vec<(&'static str, &'static str)>, on: impl Fn(&str, bool) + 'static, other: impl Fn(Vec<String>) + 'static) -> Result<(Keys, Vec<String>), String> {
    let e = |e: glib::Error| e.to_string();
    // a connection of its own: the system wants to be told which program it is before anything else is asked on it
    let address = gio::dbus_address_get_for_bus_sync(gio::BusType::Session, gio::Cancellable::NONE).map_err(e)?;
    let bus = gio::DBusConnection::for_address_future(&address, gio::DBusConnectionFlags::AUTHENTICATION_CLIENT | gio::DBusConnectionFlags::MESSAGE_BUS_CONNECTION, None).await.map_err(e)?;
    let _ = bus.call_future(Some(PORTAL), DESK, "org.freedesktop.host.portal.Registry", "Register", Some(&glib::Variant::tuple_from_iter(["io.github.dazfasta.Alcove".to_variant(), opts(&[])])), None, gio::DBusCallFlags::NONE, 4000).await;
    let s = |x: &str| x.to_variant();
    let d = ask(&bus, KEYS, "CreateSession", |k| glib::Variant::tuple_from_iter([opts(&[("handle_token", s(k)), ("session_handle_token", s(k))])])).await?.ok_or("no")?;
    let session = d.get("session_handle").and_then(|v| v.str().map(str::to_string)).ok_or("no session")?;
    let on = Rc::new(on); let ids: Vec<&'static str> = want.iter().map(|w| w.0).collect();
    let said = move |got: Vec<(String, Dict)>| -> Vec<String> { ids.iter().map(|w| got.iter().find(|g| g.0 == *w).and_then(|g| g.1.get("trigger_description")?.str().map(str::to_string)).unwrap_or_default()).collect() };
    let mut ears: Vec<_> = [("Activated", true), ("Deactivated", false)].map(|(signal, down)| { let (on, mine) = (on.clone(), session.clone()); bus.subscribe_to_signal(Some(PORTAL), Some(KEYS), Some(signal), Some(DESK), None, gio::DBusSignalFlags::NONE, move |x| { let p = x.parameters; if p.child_value(0).str() == Some(&mine) && let Some(id) = p.child_value(1).str() { on(id, down) } }) }).into();
    let (mine, said2) = (session.clone(), said.clone()); ears.push(bus.subscribe_to_signal(Some(PORTAL), Some(KEYS), Some("ShortcutsChanged"), Some(DESK), None, gio::DBusSignalFlags::NONE, move |x| { let p = x.parameters; if p.child_value(0).str() == Some(&mine) && let Some(got) = p.child_value(1).get::<Vec<(String, Dict)>>() { other(said2(got)) } }));
    let keys = Keys { bus: bus.clone(), session: session.clone(), _ears: ears };
    let list: Vec<(String, Dict)> = want.iter().map(|(id, what)| (id.to_string(), Dict::from([("description".to_string(), what.to_variant())]))).collect();
    let d = ask(&bus, KEYS, "BindShortcuts", |k| glib::Variant::tuple_from_iter([glib::variant::ObjectPath::try_from(session.clone()).expect("a path").to_variant(), list.to_variant(), s(""), opts(&[("handle_token", s(k))])])).await?.ok_or("no")?;
    Ok((keys, said(d.get("shortcuts").and_then(|v| v.get::<Vec<(String, Dict)>>()).unwrap_or_default())))
}
