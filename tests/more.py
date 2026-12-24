"""Search, old messages, devices, trying the microphone, and staying in the background. Run like duo.py."""
from duo import *
if __name__ == "__main__":
    meet("sv"); do("a", "say the blue elephant"); do("a", "go 1"); do("a", "say a word in games"); do("a", "go 0"); t = time.time(); do("a", "many 700"); until("b", "find nr 699", lambda x: x == "1", "700 messages arrived", 30)
    do("a", "go 1"); time.sleep(.5); do("a", "go 0"); time.sleep(1); print("shown", do("a", "shown")); do("a", "earlier"); time.sleep(.4); print("shown", do("a", "shown")); do("a", "earlier"); time.sleep(.4); print("shown", do("a", "shown"))
    do("a", "go 2"); time.sleep(.5); print("found", do("a", "find elephant"), do("a", "find WORD"), do("a", "find nr 5"), do("a", "find nothing like this")); do("a", "find elephant"); do("a", "openfound"); time.sleep(1.4); print("an old message is found and shown:", do("a", "seen")); do("a", "shot m-old")
    do("b", "findopen"); time.sleep(.5); do("b", "findtype nr 69"); time.sleep(.5); do("b", "pop find")
    do("a", "settings"); time.sleep(.8); print("microphones", do("a", "mics")); do("a", "trial"); until("a", "level", lambda x: float(x) > .1, "I hear myself", 6); do("a", "shot m-set1"); do("a", "scrollset 5000"); time.sleep(.4); do("a", "shot m-set2"); do("a", "close")
    do("a", "join"); do("b", "join"); time.sleep(1); do("a", "mic 1"); do("b", "heard"); until("b", "heard", lambda x: float(x) > .1, "heard after changing microphone", 8); do("a", "rest"); time.sleep(.5); print("window open:", do("a", "visible"), "| in the call:", do("b", "them")); do("b", "say while you were away"); until("a", "text", lambda x: "while you were away" in x, "a message arrives with the window closed", 8); do("a", "back"); time.sleep(.6); print("window open:", do("a", "visible"))
    print("wrong:", do("a", "wrong"), "|", do("b", "wrong")); do("a", "quit"); do("b", "quit"); print("exit codes", P["a"].returncode, P["b"].returncode)
