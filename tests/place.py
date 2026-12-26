"""What you are reading stays where it is: when earlier messages are shown, when an older one comes in late, when a friend
changes their name, and when somebody writes. At the end of the list the newest is always in sight. usage like duo.py"""
import os, sys, time, shutil; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__))); import duo; from duo import *
for r in "ab": shutil.rmtree(f"{OUT}/home-{r}", ignore_errors=True)
def ok(what, x, more=""): print("OK " if x else "WRONG", what, more if not x else "", flush=True)
def place(): y, m = do("a", "place").split(" ", 1); return int(y), m
def still(what, f, wait=lambda: time.sleep(.8)):
    """The same message at the same height, all the way."""
    p = place(); f(); worst = 0; t = time.time()
    while time.time() - t < .5: q = place(); worst = max(worst, abs(q[0] - p[0]) if q[1] == p[1] else 9999); time.sleep(.01)
    wait(); q = place(); ok(what, q[1] == p[1] and abs(q[0] - p[0]) <= 2, f"{p} became {q}"); return worst
has = lambda x: (lambda t: x in t)
nr = lambda: int(place()[1].split("nr ")[1].split()[0])
def end(what): p = place(); do("a", "scroll 999999"); time.sleep(.4); ok(what, p == place(), f"{p} became {place()}")
duo.meet("en"); do("a", "many 700"); until("b", "text", has("message nr 699"), "a long talk"); time.sleep(1.2); end("the newest is in sight at the start"); ok("only what is needed is drawn", int(do("a", "shown")) <= 200, do("a", "shown"))
# up, with the button and by itself
do("a", "go 1"); time.sleep(.5); do("a", "go 0"); time.sleep(1.2); n = int(do("a", "shown")); do("a", "scroll 1200"); time.sleep(.4); still("earlier messages", lambda: do("a", "earlier")); ok("there are more of them now", int(do("a", "shown")) == n + 100, do("a", "shown"))
do("a", "scroll 500"); p = place(); time.sleep(1); ok("near the top they come by themselves, and the text stays", place() == p and int(do("a", "shown")) == n + 200, f"{p} became {place()}, {do('a', 'shown')}")
for i in range(9): do("a", "scroll 0"); time.sleep(.45)
ok("all the way to the first one", nr() == 0 and int(do("a", "shown")) == 700, f"{place()} {do('a', 'shown')}"); h = do("a", "heads"); ok("one name, on the first of them", h == "H" + "." * 699, h[:200])
do("a", "scroll 900"); time.sleep(.5); still("the friend writes", lambda: do("b", "say something new"), lambda: until("a", "text", has("something new"), "it came"))
# far away: only the part around it is drawn, more comes on the way down, and the button goes to the newest
do("a", "go 1"); time.sleep(.5); do("a", "go 0"); time.sleep(.8); do("a", "find nr 120 about"); do("a", "openfound"); time.sleep(1.5); ok("something old is found and shown", do("a", "seen") == "true", place()); ok("and not everything between", int(do("a", "shown")) <= 300, do("a", "shown")); do("a", "shot place-old")
p = place(); do("b", "say while you read"); until("a", "text", has("while you read"), "the friend writes meanwhile"); time.sleep(.5); ok("what is read stays", place() == p, place()); m = nr()
for i in range(4): do("a", "scroll 999999"); time.sleep(.5)
ok("down again, more comes", nr() > m + 200, f"{m} {place()}"); ok("the way to the latest is offered", do("a", "jump") == "true"); time.sleep(1); end("and it leads there"); ok("where the newest is", do("a", "text").endswith("while you read"))
do("a", "find nr 50 about"); do("a", "openfound"); time.sleep(1.2); do("a", "say from far up"); time.sleep(1.2); end("saying something leads to the end too")
# many at once
do("a", "scroll 900"); time.sleep(.6); p = place(); do("b", "many 400"); until("a", "text", lambda x: x.count("nr 399") > 1, "four hundred at once"); time.sleep(1); ok("what is read stays", place() == p, f"{p} became {place()}"); do("a", "jump"); time.sleep(1.2)
if do("a", "jump") == "true": time.sleep(1.2)
end("the newest of them"); do("b", "many 400"); until("a", "text", lambda x: x.count("nr 399") > 2, "once more, at the end"); time.sleep(1.2); end("the newest in sight"); ok("in order", nr() > 340, place())
# the friend wrote something while nobody was there, and it comes in later, above something newer
do("a", "quit"); time.sleep(1); do("b", "say written while you were away"); time.sleep(.5); do("b", "quit"); start("a"); time.sleep(2); do("a", "say newer than that"); time.sleep(.6); do("a", "scroll 700"); time.sleep(.6)
still("something older comes in late", lambda: start("b", "en"), lambda: until("a", "text", has("written while you were away"), "it came late")); time.sleep(1); do("a", "shot place")
# at the end: always the newest
do("a", "go 1"); time.sleep(.6); do("a", "go 0"); time.sleep(1); do("b", "say the very last"); until("a", "text", has("the very last"), "one more"); time.sleep(.8); do("a", "scroll"); y = place(); do("a", "scroll 999999"); time.sleep(.5); ok("the end follows along", y == place(), f"{y} became {place()}")
do("a", "quit"); do("b", "quit")
