"""The soundboard: the button that plays a sound also stops it, and nothing moves. Run like duo.py."""
from duo import *
meet()
for r in "ab": do(r, "join")
until("a", "them Bo", lambda x: x.startswith("true"), "both are in the lounge"); time.sleep(1.5)
do("a", "board"); time.sleep(1); before = do("a", "pads").split(" ", 2); do("a", "press Ba dum tss"); time.sleep(.5); now = do("a", "pads").split(" ", 2); do("a", "shot board-on")
print("OK  it plays, and its button says stop" if "Ba dum tss" in now[2] else f"WRONG pads {now}"); print("OK  nothing moved" if before[0] == now[0] and now[1] != "in" else f"WRONG moved {before[:2]} {now[:2]}")
until("b", "tune", lambda x: float(x) > .05, "Bo hears it", 10); w = do("a", "pads"); do("a", "press Ba dum tss"); time.sleep(.5)
print("OK  the same button stops it" if do("a", "pads").split(" ", 2)[2] == "[]" else f"WRONG still {do('a', 'pads')}"); do("a", "shot board-off"); until("b", "them Anna", lambda x: "Ba dum" not in x, "Bo's line about it is gone", 10)
do("a", "press Air horn"); until("a", "pads", lambda x: x.endswith("[]"), "it goes back by itself when the sound ends", 20)
do("a", "press Boing"); do("a", "press Pop"); x = do("a", "pads"); print("OK  only the newest one" if "Boing" not in x else f"WRONG {x}")
for r in "ab": do(r, "quit")
