mod chat;
mod face;
mod games;
mod hotkeys;
mod hush;
mod kit;
mod peek;
mod programs;
mod motion;
mod renew;
mod ring;
mod screen;
mod sheets;
mod sound;
mod stage;
mod tray;
mod trial;
mod words;
mod window;
#[cfg(feature = "film")]
mod film;
use adw::prelude::*;

/// `alcove --code NAME` opens with a code ready to send.
/// ALCOVE_HOME: a folder of its own, so that two can run beside each other for tests. ALCOVE_BOOT: a pretend network.
fn main() -> gtk::glib::ExitCode {
    #[cfg(feature = "film")] if let Some(k) = std::env::var("ALCOVE_THIN").ok().and_then(|p| p.parse().ok()) { alcove_core::film::THIN.store(k, std::sync::atomic::Ordering::Relaxed) }
    #[cfg(feature = "film")] if let Some(p) = std::env::var("ALCOVE_LOSS").ok().and_then(|p| p.parse().ok()) { alcove_core::node::LOSE.store(p, std::sync::atomic::Ordering::Relaxed) }
    // a stream is unpacked with OpenGL; drawn with the same, the pictures never leave the graphics card
    if std::env::var_os("GSK_RENDERER").is_none() { unsafe { std::env::set_var("GSK_RENDERER", if gtk::minor_version() >= 18 { "gl" } else { "ngl" }) } }
    let own = std::env::var_os("ALCOVE_HOME").map(std::path::PathBuf::from); let flags = if own.is_some() { gtk::gio::ApplicationFlags::NON_UNIQUE } else { gtk::gio::ApplicationFlags::empty() };
    let home = own.clone().unwrap_or_else(|| gtk::glib::user_data_dir().join("alcove")); words::speak(&home);
    let app = adw::Application::builder().application_id("io.github.dazfasta.Alcove").flags(flags).build();
    app.connect_startup(|_| {
        gtk::Widget::set_default_direction(if words::from_the_right() { gtk::TextDirection::Rtl } else { gtk::TextDirection::Ltr });
        let css = gtk::CssProvider::new(); css.load_from_string(include_str!("style.css"));
        gtk::style_context_add_provider_for_display(&gtk::gdk::Display::default().expect("a screen"), &css, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION);
    });
    app.connect_activate(move |app| {
        if let Some(w) = app.active_window().or_else(|| app.windows().into_iter().next()) { return w.present() }
        let (keyring, home) = (own.is_none(), home.clone());
        let w = window::Alcove::new(app, home, keyring, || alcove_core::link::Setup { port: std::env::var("ALCOVE_PORT").ok().and_then(|p| p.parse().ok()).unwrap_or(0), bootstrap: std::env::var("ALCOVE_BOOT").ok().map(|b| vec![b]), near: trial::folder(), ..Default::default() });
        if keyring || cfg!(feature = "film") { tray::show(&w) }          // a trial window has no symbol of its own
        #[cfg(feature = "film")] film::run(&w);
        let mut a = std::env::args().skip(1); let how = a.next(); if how.as_deref() == Some("--code") { w.code_ready(a.next().unwrap_or_default()) }
        if how.as_deref() != Some("--hidden") { w.win.present() } unsafe { w.win.set_data("alcove", w.clone()) }
    });
    app.run_with_args::<&str>(&[])
}
