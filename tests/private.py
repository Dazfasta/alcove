"""Private messages with three in the room: the third never gets them. Run like duo.py."""
import runpy, sys, os
g = runpy.run_path(os.path.join(os.path.dirname(os.path.abspath(__file__)), "duo.py"), run_name="kit"); globals().update({k: g[k] for k in ("do", "until", "meet", "time", "start") if k in g})
def check(what, ok): print("OK " if ok else "WRONG", what, flush=True); ok or sys.exit(1)
T = lambda x: x == "true"
meet("sv"); old = do("a", "code"); do("a", "add"); time.sleep(.6); do("a", "make"); k = until("a", "code", lambda x: x.startswith("alcove-") and x != old, "a code for Carl"); start("c"); time.sleep(2); do("c", "add"); do("c", "name Carl"); do("c", "have"); do("c", "paste " + k)
until("b", "online Carl", T, "Bo and Carl have met"); until("c", "online Bo", T, "and the other way round"); until("b", "canwrite", lambda x: x.count("true") == 2, "everybody can be written to"); time.sleep(.7)
do("a", "close"); do("a", "back"); do("b", "say Hej allihop"); until("c", "text", lambda x: "Hej allihop" in x, "said to all")
do("b", "join"); do("c", "join"); time.sleep(.8); do("b", "volume Carl"); time.sleep(.8); do("b", "pop volume"); do("b", "shot priv-1"); do("b", "close")
do("b", "type ett utkast"); do("b", "write Carl"); time.sleep(.5); check("it opens", do("b", "at").endswith("Carl")); check("the draft stayed in the channel", do("b", "draft") == ""); do("b", "say Bara till dig"); until("c", "text", lambda x: "Bara till dig" in x, "Carl got it"); time.sleep(.6)
check("he sees that there is something new", do("c", "news").split()[3:] != [] and "1" in do("c", "news").split()[3:]); do("c", "write Bo"); time.sleep(.4); check("and it is under Bo", do("c", "at").endswith("Bo") and "1" not in do("c", "news").split()[3:])
do("c", "say Hemligt svar"); until("b", "text", lambda x: "Hemligt svar" in x, "the answer"); do("b", "like 🤫"); until("c", "text", lambda x: "🤫" in x, "a like"); time.sleep(1); do("b", "shot priv-2"); do("b", "go 0"); time.sleep(.4); check("back in the channel, with the draft", do("b", "draft") == "ett utkast"); do("b", "type "); do("b", "say Till alla igen")
until("a", "text", lambda x: "Till alla igen" in x, "Anna hears what is for all"); x = do("a", "text"); check("but nothing private: " + x, "dig" not in x and "Hemligt" not in x and "🤫" not in x)
for r in "bc": do(r, "quit")
start("b", "sv"); time.sleep(2); do("b", "write Carl"); time.sleep(.6); check("still there after a restart", do("b", "shown") == "2"); do("a", "quit"); do("b", "quit"); print("OK  all")
