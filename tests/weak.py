"""A stream on a line that gets weak: the picture gets smaller, keeps moving, and comes back.
GSETTINGS_BACKEND=memory SCREEN=2560x1440 dbus-run-session -- sh hidden.sh python3 -B tests/weak.py OUT"""
import duo; from duo import *
def tall(): return int(do("a", "sending").split()[0])
def rate(): do("b", "fps"); time.sleep(3); return int(do("b", "fps").split()[0])
if __name__ == "__main__":
    pat, node = screen(120)
    try:
        meet("en"); do("a", "size 1400 900"); do("a", "show " + node); until("b", "live", lambda x: x == "true", "Bo sees that Anna streams", 6); do("b", "watch")
        until("b", "fps", lambda x: int(x.split()[0]) > 50, "the picture moves", 15); print("    good line:", do("a", "sending"))
        do("a", "thin 700"); time.sleep(30); f = rate(); h = tall(); print("    weak line:", do("a", "sending"), "| seen:", f, "fps"); print("OK  smaller on a weak line" if 0 < h < 1440 else "WRONG same size"); print("OK  and still moving" if f >= 20 else "WRONG stutters")
        do("a", "thin 0")
        for i in range(40):
            time.sleep(3)
            if do("a", "sending") == "1440 60": break
        print("    good again:", do("a", "sending"), "after", i * 3, "s |", rate(), "fps"); print("OK  big and fast again when the line is" if do("a", "sending") == "1440 60" else "WRONG stayed small"); print("wrong:", do("a", "wrong"), "|", do("b", "wrong"))
    finally: pat.terminate()
    do("a", "quit"); do("b", "quit")
