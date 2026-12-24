//! The words, English and Swedish.
use std::sync::OnceLock;
const SV: &[(&str, &str)] = &[
    ("Text", "Text"), ("Voice", "Röst"), ("Lounge", "Soffan"), ("general", "allmänt"), ("games", "spel"), ("pictures", "bilder"),
    ("Connected", "Ansluten"), ("Encrypted", "Krypterat"), ("Only the two of you can read this", "Bara ni två kan läsa det här"),
    ("Message #{}", "Skriv i #{}"), ("Send", "Skicka"), ("Emoji", "Emoji"), ("Add a file", "Lägg till en fil"), ("You", "Du"), ("Friend", "Vän"),
    ("Mute", "Stäng av mikrofonen"), ("Unmute", "Slå på mikrofonen"), ("Leave", "Lämna"), ("Join", "Gå med"), ("Settings", "Inställningar"), ("Online", "Online"),
    ("People", "Personer"), ("Full screen", "Helskärm"), ("Volume", "Volym"), ("Quality", "Kvalitet"), ("Native", "Skärmens egen"), ("LIVE", "LIVE"),
    ("{} is streaming", "{} streamar"), ("Watch", "Titta"), ("Stop watching", "Sluta titta"), ("{} is writing", "{} skriver"), ("Today", "I dag"),
    ("This is the start of #{}", "Här börjar #{}"), ("Links are only text. Nothing is contacted until you click.", "Länkar är bara text. Inget kontaktas förrän du klickar."),
    ("In voice", "I samtal"), ("Preview: the friend is made up, and nothing is sent yet", "Förhandsvisning: vännen är påhittad och inget skickas än"),
    ("Cancel", "Avbryt"),
    ("To the latest", "Till det senaste"),
    ("React", "Reagera"),
    ("Answer", "Svara"),
    ("Copy", "Kopiera"),
    ("Edit", "Ändra"),
    ("Delete", "Ta bort"),
    ("Edited", "Ändrat"),
    ("Answering", "Svarar"),
    ("yourself", "dig själv"),
    ("Editing", "Ändrar"),
    ("Esc to cancel", "Esc för att avbryta"),
    ("Add a friend", "Lägg till en vän"),
    ("Share your screen", "Dela din skärm"),
    ("Turn off all sound", "Stäng av allt ljud"),
    ("Streaming", "Streamar"),
    ("Stop", "Sluta"),
    ("Close", "Stäng"),
    ("Colour", "Färg"),
    ("For buttons and what is chosen", "För knappar och det som är valt"),
    ("Keep still", "Håll stilla"),
    ("No animations", "Inga animationer"),
    ("Remove noise", "Ta bort brus"),
    ("Takes away fans and keyboards from your microphone", "Tar bort fläktar och tangentbord från din mikrofon"),
    ("Links", "Länkar"),
    ("Always only text. No previews, and nothing is contacted until you click", "Alltid bara text. Inga förhandsvisningar, och inget kontaktas förrän du klickar"),
    ("Send this code to your friend. You only need it once.", "Skicka koden till din vän. Den behövs bara en gång."),
    ("Or paste the code you got", "Eller klistra in koden du fick"),
    ("Blue", "Blå"),
    ("Mint", "Mint"),
    ("Rose", "Rosa"),
    ("Amber", "Bärnsten"),
    ("Violet", "Violett"),
];
fn swedish() -> bool {
    static S: OnceLock<bool> = OnceLock::new();
    *S.get_or_init(|| ["ALCOVE_LANG", "LANGUAGE", "LC_ALL", "LC_MESSAGES", "LANG"].iter().find_map(|k| std::env::var(k).ok().filter(|v| !v.is_empty())).is_some_and(|v| v.starts_with("sv")))
}
pub fn t(s: &'static str) -> &'static str { if swedish() { SV.iter().find(|w| w.0 == s).map_or(s, |w| w.1) } else { s } }
pub fn t1(s: &'static str, a: &str) -> String { t(s).replace("{}", a) }
