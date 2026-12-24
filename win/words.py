#!/usr/bin/env python3
"""Makes win/app/Words.cs from src/words.rs, so that both windows say the same."""
import re,os
D=os.path.dirname(os.path.abspath(__file__)); s=open(D+"/../src/words.rs").read(); L=re.findall(r'^\s*\("((?:[^"\\]|\\.)*)",\s*"((?:[^"\\]|\\.)*)"\),',s,re.M)
open(D+"/app/Words.cs","w").write("// Made from src/words.rs by win/words.py. Do not change by hand.\nusing System.Collections.Generic;\nnamespace Alcove;\nstatic partial class W\n{\n    static readonly Dictionary<string, string> Sv = new()\n    {\n"+"".join(f'        ["{a}"] = "{b}",\n' for a,b in dict(L).items())+"    };\n}\n")
