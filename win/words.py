#!/usr/bin/env python3
"""Makes win/app/Words.cs from src/words.rs and lang/, so that both windows say the same."""
import re,os
D=os.path.dirname(os.path.abspath(__file__))+"/.."; s=open(D+"/src/words.rs",encoding="utf8").read(); L=re.findall(r'^\s*\("((?:[^"\\]|\\.)*)",\s*"((?:[^"\\]|\\.)*)"\),',s,re.M); q=lambda x:x.replace("\\","\\\\").replace('"','\\"')
A={"sv":dict(L)}
for l in "de","es","fr","ar": A[l]={q(a):q(b) for a,b in (r.split("\t") for r in open(f"{D}/lang/{l}.tsv",encoding="utf8").read().splitlines())}
row=lambda d:"".join(f'            ["{a}"] = "{b}",\n' for a,b in d.items())
open(D+"/win/app/Words.cs","w",encoding="utf8").write("// Made from src/words.rs and lang/ by win/words.py. Do not change by hand.\nusing System.Collections.Generic;\nnamespace Alcove;\nstatic partial class W\n{\n    static Dictionary<string, string> In(string lang) => lang switch\n    {\n"+"".join(f'        "{l}" => new()\n        {{\n{row(d)}        }},\n' for l,d in A.items())+"        _ => new(),\n    };\n}\n")
