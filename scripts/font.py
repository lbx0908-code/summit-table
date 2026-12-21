from pathlib import Path
import sys
from fontTools import subset
from fontTools.ttLib import TTFont
from fontTools.varLib.instancer import instantiateVariableFont

root = Path(__file__).resolve().parents[1]
font = instantiateVariableFont(TTFont(sys.argv[1]), {"wght": 540}, inplace=True)
chars = "".join(path.read_text(encoding="utf-8") for path in (root / "src").rglob("*.rs"))
cut = subset.Subsetter()
cut.populate(text=chars + "".join(chr(index) for index in range(32, 127)))
cut.subset(font)
for record in font["name"].names:
    if record.nameID in {1, 3, 4, 6, 16}:
        record.string = "SummitScoreboard".encode(record.getEncoding())
output = root / "assets" / "scoreboard.ttf"
output.parent.mkdir(exist_ok=True)
font.save(output)
