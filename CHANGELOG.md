# Changelog

## 0.0.3

- **Push to talk** and a **mute key** that work inside games, for those who want them, on Linux and Windows. Both are off unless you turn them on: Settings → Sound
- **A stream that holds up on a weak network**: it gets smaller, or shows fewer pictures a second, instead of stuttering, and comes back when the network does
- **A stream closer to now.** A picture is only made when it can leave, so none of them waits in line behind older ones. In our tests the longest stop on a slow line went from 0.39 seconds to 0.1, and at home from 0.18 to 0.1
- **The picture stays clean.** A short hiccup on Wi-Fi could leave a stream smeared until you looked away and back
- **Finds your games by itself**, wherever they came from: Steam, Lutris, a launcher or just a folder, on Linux and Windows
- **Long conversations are light.** What you see is drawn, and more comes by itself when you scroll up. What you are reading stays where it is when somebody writes, and something very old opens at once from the search
- **Tidier window**: click the name at the top left to see everybody in the room, and ring them from the row of the lounge. Donate has its place at the top
- **Private messages**: right-click somebody and choose "Send a private message". Only the two of you get it, also when more are in the room. Both need this version
- **Your own picture**: choose one in the settings and the others see it beside your name, everywhere. It goes straight to your friends, encrypted like everything else
- Crossed headphones beside a name show that somebody has turned off all sound, you too. Before, only a muted microphone showed
- Windows: a stream is drawn without waiting for the screen, so it runs evenly on a computer without a strong graphics card. One that still cannot keep up asks for a lower quality by itself
- Linux: the list of sounds for a stream also has the programs that are quiet right now
- Linux: the sound of a game is found when the game talks to PipeWire directly, too
- Linux: a sharper stream from a screen that shows more than 60 pictures a second
- Linux: the call goes on when the sound system stumbles, or the headset is pulled out
- **Linux: everybody is heard when you go in with your microphone off.** Before, nothing came out of your speakers
- **Linux: your friends go on hearing you when you change microphone** in the middle of a call, or plug the headset in again
- Linux: a friend who talked just as you went in could stay silent for the whole call
- **No microphone? You can still go into the lounge and listen.** Plug one in and you are heard
- Sitting alone in the lounge costs next to nothing
- Friends behind difficult routers find each other more surely

## 0.0.2

- **Ring your friends.** The phone at the top rings everybody who is not in the lounge yet. They see who it is, and answer or decline. The ringtone is Alcove's own, a sound of yours, or none: Settings → Sound. Those who ring and those who are rung both need 0.0.2
- **Six languages**: English, Swedish, German, Spanish, French and Arabic. Alcove follows your computer, or choose one under Settings → General (on Windows: Settings → Alcove). The translations are not checked by native speakers yet, so tell us if something sounds wrong
- **LIVE beside your own name** while you stream, and small sounds when a stream begins and ends
- The soundboard stays where it is: the button you play a sound with is also the one that stops it
- While you stream, your own picture comes up above **In voice**, and **Change** shows another screen or window without stopping the stream
- Right-click a friend in the lounge to mute them or change how loud they are. Right-click a stream to do the same with its sound, or to watch it in its own window
- You can stream at 30, 60 or 100 frames a second. 60 is what you get if you choose nothing
- A game that runs shows up with its picture and one button: it streams the game with only the game's sound, the way you streamed last time
- Rest the mouse on a friend's LIVE to see a small picture of the stream, and watch from there. Two presses on the friend also opens it
- The game somebody plays is shown under their name in the lounge
- On GNOME the game button asks nothing: a tiny extension that comes with Alcove says which window is the game (log out and in once after installing)
- **Voice holds up on a bad network**: every piece of voice is sent twice, so a lost packet is not heard
- **Back faster after a network change**: from Wi-Fi to the phone's network, or a VPN turned on or off
- **New sounds** all through the app: warm, round and short, in stereo, all with the same voice. You hear when you go into the lounge and when you hang up, when a friend does, when a stream begins and ends, when somebody starts or stops watching yours, when somebody writes and when you do, when you change channel, and when somebody rings
- **See your own stream**: a small picture of what the others see, beside the buttons of the call, from the moment you go live
- **A line at the top when nobody can hear you**: your microphone is off, or nothing at all comes from it. One press turns it on, or lets you choose another
- **Updates inside the app**, on Linux and Windows. Alcove tells you when there is a new version, and one press fetches it, puts it in place and opens it again.
  Only a file signed with Alcove's own key is accepted. It asks GitHub twice a day, and you can turn that off
- **Windows: a real installer.** Open `Alcove-Setup.exe` and press Install: Alcove is in the Start menu, and you remove it under Settings → Apps. Your friends and your history from 0.0.1 are still there
- Windows: the buttons in the corner of the window were black on dark when Windows was in light mode
- **Linux: a new look**, the way GNOME's own apps look. It follows your light or dark style and your accent colour, and fits in a narrow window
- **Linux: a symbol in the top bar**, as on Windows. Open Alcove from there, or press Quit to end it completely. (GNOME needs the AppIndicator extension for it; Ubuntu has it already)
- **Linux: the window no longer freezes when somebody starts to watch your stream.** An app with a paused sound could hold it up for half a minute
- Linux: "Look around on your own" is now "Try it with a test friend", and stays in the same window. The friend answers you and shows you around, and one press takes it all away again. It used to open two more windows
- **Linux: Alcove could crash** when you clicked in the chat after deleting a message, or after using any other button that comes up over one
- Linux: the page with the number to compare is as tall as it has to be. Its last buttons were cut off
- Linux: Quit ends Alcove at once, whatever is open

If you have 0.0.1: download this one by hand, once. From now on it updates itself.

## 0.0.1

The first public version, for Linux and Windows.

- **Peer-to-peer chat, voice and streaming for up to eight friends.** No server and no account: everybody is connected straight to everybody else, with keys of their own
- Write, answer, react, change and search. What was written while you were away arrives when you are back
- Talk in the lounge, with noise and echo taken away, a soundboard, and a song you listen to together
- Stream a screen or a window with its sound. Nothing is sent until somebody watches
- Send files and pictures. Links are only text: no previews, and nothing is contacted until you click
- Light: nothing is worked out while nothing happens, and big photos are kept small in memory

It is early. It is tested on test machines, hardly between real people yet, and no outside expert has reviewed it. Windows 10 has not been tried yet.
The app does not update itself yet: new versions show up on this page.
