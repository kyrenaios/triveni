#!/usr/bin/env python3
"""The groups of lines that MITRA-parallel aligns as one, for translate.py.

    beads.py TEXT OUT.json sa-bo_matches.ndjson.gz [sa-zh_matches.ndjson.gz ...]
"""

import gzip
import json
import sys

text, out, *files = sys.argv[1:]
groups = []
for name in files:
    with gzip.open(name, "rt") as f:
        groups += [json.loads(line)["root_segnr"] for line in f if f'"filename": "{text}"' in line]
with open(out, "w") as f:
    json.dump([g for g in groups if len(g) > 1], f)
print(len(groups), "matches")
