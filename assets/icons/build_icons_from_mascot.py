"""Builds crisp, authentic multi-size Windows .ico files directly from assets/husky_icon.png."""
from pathlib import Path
from PIL import Image, ImageDraw, ImageFilter

ROOT = Path(__file__).resolve().parents[2]
MASCOT_PATH = ROOT / "assets" / "husky_icon.png"
OUT_DIR = ROOT / "assets" / "icons"

def make_shadow(alpha_img: Image.Image, radius: int = 8, opacity: float = 0.45) -> Image.Image:
    s = alpha_img.copy().filter(ImageFilter.GaussianBlur(radius))
    return s.point(lambda p: int(p * opacity))

def render_recycle_empty(mascot: Image.Image) -> Image.Image:
    """Real Husky peeking from behind a clean empty matte-slate bowl."""
    canvas = Image.new("RGBA", (256, 256), (0, 0, 0, 0))
    # Mascot peeking above bowl
    m = mascot.resize((178, 178), Image.Resampling.LANCZOS)
    canvas.alpha_composite(m, (39, 10))
    # Sleek empty bowl in front
    bowl = Image.new("RGBA", (256, 256), (0, 0, 0, 0))
    d = ImageDraw.Draw(bowl)
    # Bowl rim + dark empty interior
    d.ellipse((34, 146, 222, 194), fill=(36, 42, 52, 255), outline=(22, 26, 33, 255), width=4)
    d.ellipse((46, 154, 210, 186), fill=(18, 22, 28, 255))
    # Bowl body trapezoid (rounded bottom)
    d.polygon([(34, 170), (222, 170), (236, 232), (20, 232)], fill=(44, 52, 64, 255), outline=(20, 24, 30, 255))
    d.rounded_rectangle((20, 212, 236, 242), radius=14, fill=(44, 52, 64, 255), outline=(20, 24, 30, 255), width=3)
    # Clean thin ice-blue stripe accent
    d.rounded_rectangle((28, 198, 228, 208), radius=4, fill=(77, 195, 255, 255))
    # Re-draw top rim highlight crisp
    d.arc((36, 148, 220, 192), start=180, end=360, fill=(220, 228, 238, 230), width=4)
    canvas.alpha_composite(bowl)
    return canvas

def render_recycle_full(mascot: Image.Image) -> Image.Image:
    """Real Husky behind a FULL bowl with crisp ivory bone peeking out."""
    canvas = render_recycle_empty(mascot)
    bone = Image.new("RGBA", (256, 256), (0, 0, 0, 0))
    d = ImageDraw.Draw(bone)
    # Subtle warm pile inside rim
    d.ellipse((54, 150, 202, 184), fill=(182, 134, 78, 255), outline=(120, 84, 44, 255), width=2)
    # Crisp tilted bone badge on bottom-right of bowl
    b_layer = Image.new("RGBA", (128, 64), (0, 0, 0, 0))
    bd = ImageDraw.Draw(b_layer)
    fill = (244, 239, 225, 255)
    out = (30, 34, 42, 255)
    for (cx, cy) in [(26, 22), (26, 42), (102, 22), (102, 42)]:
        bd.ellipse((cx - 12, cy - 12, cx + 12, cy + 12), fill=fill, outline=out, width=3)
    bd.rectangle((26, 22, 102, 42), fill=fill)
    bd.line([(26, 22), (102, 22)], fill=out, width=3)
    bd.line([(26, 42), (102, 42)], fill=out, width=3)
    rot = b_layer.rotate(18, expand=True, resample=Image.Resampling.BICUBIC)
    bone.alpha_composite(rot, (116, 132))
    canvas.alpha_composite(bone)
    return canvas

def render_this_pc(mascot: Image.Image) -> Image.Image:
    """Sleek obsidian rounded monitor framing the REAL Husky mascot."""
    canvas = Image.new("RGBA", (256, 256), (0, 0, 0, 0))
    d = ImageDraw.Draw(canvas)
    # Stand & base
    d.rounded_rectangle((106, 190, 150, 224), radius=6, fill=(58, 66, 78, 255), outline=(22, 26, 32, 255), width=3)
    d.rounded_rectangle((68, 214, 188, 236), radius=10, fill=(68, 76, 90, 255), outline=(22, 26, 32, 255), width=3)
    # Monitor outer bezel
    d.rounded_rectangle((16, 26, 240, 196), radius=22, fill=(36, 42, 52, 255), outline=(18, 22, 28, 255), width=4)
    # Screen backdrop
    d.rounded_rectangle((28, 38, 228, 182), radius=14, fill=(24, 34, 48, 255), outline=(77, 195, 255, 110), width=2)
    # Real Husky portrait centered inside screen
    m = mascot.resize((132, 132), Image.Resampling.LANCZOS)
    canvas.alpha_composite(m, (62, 44))
    return canvas

def render_husky_folder(mascot: Image.Image) -> Image.Image:
    """Modern matte-slate Windows folder with crisp ice-blue tab line and REAL Husky sticker."""
    canvas = Image.new("RGBA", (256, 256), (0, 0, 0, 0))
    d = ImageDraw.Draw(canvas)
    # Back tab
    d.rounded_rectangle((18, 42, 118, 96), radius=14, fill=(46, 54, 66, 255), outline=(20, 24, 30, 255), width=3)
    # Main folder body
    d.rounded_rectangle((18, 68, 238, 226), radius=18, fill=(56, 65, 80, 255), outline=(20, 24, 30, 255), width=4)
    # Ice-blue accent strip
    d.rectangle((22, 82, 234, 92), fill=(77, 195, 255, 255))
    # Subtle sheen on bottom half
    d.rounded_rectangle((22, 196, 234, 222), radius=14, fill=(42, 49, 60, 255))
    # Real Husky mascot badge
    m = mascot.resize((116, 116), Image.Resampling.LANCZOS)
    canvas.alpha_composite(m, (70, 98))
    return canvas

def main() -> None:
    OUT_DIR.mkdir(parents=True, exist_ok=True)
    mascot = Image.open(MASCOT_PATH).convert("RGBA")
    specs = {
        "recycle_empty": render_recycle_empty(mascot),
        "recycle_full": render_recycle_full(mascot),
        "this_pc": render_this_pc(mascot),
        "husky_folder": render_husky_folder(mascot),
    }
    sizes = [(16, 16), (32, 32), (48, 48), (64, 64), (128, 128), (256, 256)]
    for name, img in specs.items():
        # Save crisp preview PNG + real multi-size ICO
        img.save(OUT_DIR / f"{name}.ico", format="ICO", sizes=sizes)
        img.resize((256, 256), Image.Resampling.LANCZOS).save(OUT_DIR / f"{name}.png")
    # Build clean contact sheet for inspection
    sheet = Image.new("RGBA", (680, 190), (18, 21, 27, 255))
    sd = ImageDraw.Draw(sheet)
    labels = [("recycle_empty", "Recycle Empty"), ("recycle_full", "Recycle Full"), ("this_pc", "This PC"), ("husky_folder", "Husky Folder")]
    for i, (key, lbl) in enumerate(labels):
        im = specs[key].resize((128, 128), Image.Resampling.LANCZOS)
        x = 26 + i * 162
        sheet.alpha_composite(im, (x, 18))
        sd.text((x + 22, 156), lbl, fill=(228, 234, 244, 255))
    sheet.convert("RGB").save(OUT_DIR / "contact_sheet.png")
    print(f"Built 4 authentic multi-size ICOs (16..256) in {OUT_DIR}")

if __name__ == "__main__":
    main()
