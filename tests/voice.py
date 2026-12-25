"""How does it sound? A recording goes in as Anna's microphone, what Bo hears is written down. Silent.
usage: VOICE_SPEECH=speech.wav VOICE_LOSS=5 ... tests/voice.py OUT   (like duo.py)"""
import os, sys
speech, loss = os.environ["VOICE_SPEECH"], os.environ.get("VOICE_LOSS", "0")
from duo import *
start_ = start
def start(r, lang="en"):
    os.environ.pop("ALCOVE_MIC", None); os.environ.pop("ALCOVE_EAR", None); os.environ["ALCOVE_LOSS"] = "0"
    if r == "a": os.environ["ALCOVE_MIC"] = speech
    else: os.environ["ALCOVE_EAR"] = OUT + "/heard.raw"; os.environ["ALCOVE_LOSS"] = loss
    start_(r, lang)
import duo; duo.start = start
meet("en"); do("b", "join"); do("b", "mute"); time.sleep(1); do("a", "join"); time.sleep(26)
for r in "ab": do(r, "quit")
