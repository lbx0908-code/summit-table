"""Build the Harbor Invitational store illustrations with python3 store/harbor_art.py.

Needs Pillow. All inputs are part of this checkout. The tournament artwork and
foreground props are taken from the game. See ASSETS.md and assets/OFL.txt.
"""

from pathlib import Path

from PIL import Image, ImageChops, ImageDraw, ImageFilter, ImageFont, ImageOps


STORE = Path(__file__).resolve().parent
ASSETS = STORE.parent / 'assets'
FACE = ASSETS / 'scoreboard.ttf'
LANCZOS = Image.Resampling.LANCZOS


def gradient(size, colors):
    strip = Image.new('RGB', (1, len(colors)))
    for i, color in enumerate(colors):
        strip.putpixel((0, i), color)
    return strip.resize(size, Image.Resampling.BILINEAR)


def lettering(text, size, tracking, weight):
    """Center by the visible contours rather than the font's line metrics."""
    advance = size + tracking
    font = ImageFont.truetype(FACE, 2 * size)
    mask = Image.new('L', (2 * advance * (len(text) + 1), 4 * size))
    pen = ImageDraw.Draw(mask)
    for index, glyph in enumerate(text):
        pen.text((2 * advance * (index + 1), 2 * size), glyph, font=font,
                 anchor='mm', fill=255, stroke_width=2 * weight)
    mask = mask.crop(mask.getbbox())
    return mask.resize((mask.width // 2, mask.height // 2), LANCZOS)


def gold(image, mask, center, depth):
    x = center[0] - mask.width // 2
    y = center[1] - mask.height // 2
    margin = depth * 5
    soft = ImageOps.expand(mask, margin).filter(ImageFilter.GaussianBlur(depth * 1.6))
    image.paste('#230309', (x - margin, y - margin + depth), soft)
    for offset in range(depth, 0, -1):
        image.paste('#5c200d' if offset == depth else '#9e511c', (x, y + offset), mask)
    shine = gradient(mask.size, [(255, 255, 228), (255, 229, 155), (255, 245, 199),
                                 (245, 186, 77), (255, 224, 135), (255, 242, 197)])
    image.paste(shine, (x, y), mask)
    bevel = Image.new('L', mask.size)
    bevel.paste(mask, (1, max(1, depth // 3)))
    image.paste('#ffffed', (x, y), ImageChops.subtract(mask, bevel))


def foreground(image, shot, center, width, cards):
    # Only the exposed pair and three nearby stacks. No UI or name plates.
    if cards:
        prop = shot.crop((444, 610, 833, 808))
        # The ivory border is much lighter than the felt. Closing the mask
        # fills the dark pips too, preserving the original cards and type.
        mask = prop.getchannel('G').point(lambda g: 255 if g > 122 else 0)
        outside = mask.copy()
        ImageDraw.floodfill(outside, (0, 0), 100)
        mask = outside.point(lambda p: 0 if p == 100 else 255)
        if not 0.53 < mask.histogram()[255] / (prop.width * prop.height) < 0.76:
            raise ValueError('Recheck the exposed pair in lan-flop.png')
    else:
        prop = shot.crop((110, 606, 389, 779))
        # Include the renderer's own contact shadows. Feather into the
        # matching felt instead of cutting through the dark chip edges.
        mask = Image.new('L', prop.size)
        ImageDraw.Draw(mask).polygon([(15, 98), (26, 69), (78, 57), (87, 22),
                                     (112, 8), (171, 8), (187, 48), (244, 57),
                                     (267, 85), (266, 151), (219, 163), (125, 152),
                                     (69, 164), (17, 151)], fill=255)
        mask = mask.filter(ImageFilter.GaussianBlur(5))
    prop.putalpha(mask)
    prop = prop.resize((width, round(width * prop.height / prop.width)), LANCZOS)
    x = center[0] - prop.width // 2
    y = center[1] - prop.height // 2
    if cards:
        shadow = prop.getchannel('A').filter(ImageFilter.GaussianBlur(5))
        image.paste('#30040a', (x + 2, y + 7), shadow)
    image.paste(prop, (x, y), prop)


def cover(scene, shot):
    if scene.size != (1536, 1024) or shot.size != (1280, 960):
        raise ValueError('Recheck the crop coordinates with the new source frames')
    image = scene.crop((0, 0, 1536, 864))
    # Preserve the narrow counters of 巅 at the 640 px handheld preview size.
    gold(image, lettering('巅峰牌桌', 188, 21, 0), (768, 417), 4)
    gold(image, lettering('海港邀请赛', 64, 22, 0), (768, 566), 2)
    pen = ImageDraw.Draw(image)
    for sign in [-1, 1]:
        x = 768 + sign * 225
        pen.polygon([(x, 558), (x + 8, 566), (x, 574), (x - 8, 566)], '#ffe5a0')
        pen.polygon([(x + sign * 18, 564), (x + sign * 170, 566),
                     (x + sign * 18, 568)], '#f4c276')
    foreground(image, shot, (539, 737), 341, False)
    foreground(image, shot, (917, 732), 440, True)
    return image


def icon(scene):
    # A separate square composition of two table opponents, stage lights
    # and felt. Keep the center mark clear of the Launcher's corner crop.
    image = scene.crop((271, 0, 783, 512))
    center = (256, 318)
    mask = Image.new('L', (1024, 1024))
    pen = ImageDraw.Draw(mask)

    def disc(r, fill, arc=None):
        x, y = center
        box = (2 * (x - r), 2 * (y - r), 2 * (x + r), 2 * (y + r))
        if arc is None:
            pen.ellipse(box, fill)
        else:
            pen.pieslice(box, arc - 9, arc + 9, fill)

    disc(169, 255)
    image.paste(gradient(image.size, [(230, 62, 50), (186, 23, 32), (112, 2, 16)]),
                mask=mask.resize(image.size, LANCZOS))
    disc(160, 0)
    for angle in range(0, 360, 45):
        disc(166, 255, angle)
    disc(130, 0)
    disc(124, 255)
    disc(115, 0)
    chip = mask.resize(image.size, LANCZOS)
    spade = lettering('♠', 188, 0, 2)
    chip.paste(spade, (center[0] - spade.width // 2, center[1] - spade.height // 2))
    image.paste(gradient(image.size, [(255, 226, 122), (255, 251, 208),
                                      (255, 195, 74), (255, 234, 149)]), mask=chip)
    return image


if __name__ == '__main__':
    arena = Image.open(ASSETS / 'scene/final.png').convert('RGB')
    frame = Image.open(STORE / 'lan-flop.png').convert('RGB')
    cover(arena, frame).save(STORE / 'cover.png')
    icon(arena).save(STORE / 'icon.png')
