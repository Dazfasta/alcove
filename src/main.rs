mod chat;
mod face;
mod kit;
mod motion;
mod words;
mod window;
#[cfg(feature = "film")]
mod film;
use adw::prelude::*;

fn main() -> gtk::glib::ExitCode {
    let app = adw::Application::builder().application_id("io.github.dazfasta.Alcove").build();
    app.connect_startup(|_| {
        adw::StyleManager::default().set_color_scheme(adw::ColorScheme::ForceDark);
        let css = gtk::CssProvider::new();
        css.load_from_string(include_str!("style.css"));
        gtk::style_context_add_provider_for_display(&gtk::gdk::Display::default().expect("a screen"), &css, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION);
    });
    app.connect_activate(|app| {
        if let Some(w) = app.active_window() { return w.present() }
        let w = window::Alcove::new(app);
        #[cfg(feature = "film")]
        film::run(&w);
        w.win.present();
    });
    app.run()
}
