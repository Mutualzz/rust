from pathlib import Path

from fontTools.ttLib import TTFont
from fontTools.varLib import instancer

FONTS = Path(__file__).resolve().parent.parent / "apps/desktop/assets/fonts"
OUTPUT = FONTS / "rubik-static"
FAMILY = "Mutualzz Rubik"
WEIGHTS = {
    300: "Light",
    400: "Regular",
    500: "Medium",
    600: "SemiBold",
    700: "Bold",
    800: "ExtraBold",
    900: "Black",
}
NAMES_TO_REPLACE = (1, 2, 3, 4, 6, 16, 17, 21, 22, 25)


def set_names(font, weight_name, italic):
    style = f"{weight_name} Italic" if italic else weight_name
    style = "Italic" if style == "Regular Italic" else style
    compact_family = FAMILY.replace(" ", "")
    compact_style = style.replace(" ", "")
    names = font["name"]
    for name_id in NAMES_TO_REPLACE:
        names.removeNames(nameID=name_id)
    values = {
        1: FAMILY if weight_name == "Regular" else f"{FAMILY} {weight_name}",
        2: "Italic" if italic else "Regular",
        3: f"{compact_family}-{compact_style}",
        4: f"{FAMILY} {style}",
        6: f"{compact_family}-{compact_style}",
        16: FAMILY,
        17: style,
    }
    for name_id, value in values.items():
        names.setName(value, name_id, 3, 1, 0x409)


def generate(source, italic):
    for weight, weight_name in WEIGHTS.items():
        variable = TTFont(FONTS / source)
        font = instancer.instantiateVariableFont(variable, {"wght": weight})
        if "STAT" in font:
            del font["STAT"]
        font["OS/2"].usWeightClass = weight
        set_names(font, weight_name, italic)
        suffix = "Italic" if italic else ""
        font.save(OUTPUT / f"Rubik-{weight}{suffix}.ttf")


OUTPUT.mkdir(exist_ok=True)
generate("Rubik-Variable.ttf", False)
generate("Rubik-Italic-Variable.ttf", True)
