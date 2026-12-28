"""Cut the three interface weights from Inter's variable font.

    python3 -I build.py InterVariable.ttf desktop/gpui/fonts

Needs fontTools. The result keeps Inter's copyright and licence records and
has its own family name, so an installed Inter never replaces it.
"""

import sys

from fontTools import subset
from fontTools.ttLib import TTFont
from fontTools.varLib.instancer import instantiateVariableFont

FAMILY = "Formation Sans"
# Latin, Greek, Cyrillic, punctuation, currency, arrows, maths, box drawing
# and the marks the interface uses. The system supplies every other script.
KEEP = (
    "U+0020-024F,U+0259,U+02B0-03FF,U+0400-04FF,U+1E00-1EFF,U+2000-206F,"
    "U+2070-209F,U+20A0-20BF,U+2100-214F,U+2190-22FF,U+2318,U+2325,U+23CE,"
    "U+2500-25FF,U+2713,U+2717,U+FFFD"
)
FEATURES = ["kern", "liga", "calt", "ccmp", "locl", "mark", "mkmk", "tnum", "case"]

source, out = sys.argv[1:]
for weight, style in ((400, "Regular"), (500, "Medium"), (600, "SemiBold")):
    font = instantiateVariableFont(TTFont(source), {"wght": weight, "opsz": 14})
    options = subset.Options(layout_features=FEATURES, hinting=False)
    options.name_IDs = ["*"]
    cutter = subset.Subsetter(options)
    cutter.populate(unicodes=subset.parse_unicodes(KEEP))
    cutter.subset(font)
    names = font["name"]
    for old in (3, 16, 17, 21, 22, 25):
        names.removeNames(nameID=old)
    for key, text in {
        1: FAMILY if style == "Regular" else f"{FAMILY} {style}",
        2: "Regular",
        3: f"{FAMILY} {style} from Inter 4.1",
        4: f"{FAMILY} {style}",
        6: f"FormationSans-{style}",
        16: FAMILY,
        17: style,
    }.items():
        names.setName(text, key, 3, 1, 0x409)
    font["OS/2"].usWeightClass = weight
    font.save(f"{out}/FormationSans-{style}.ttf")
