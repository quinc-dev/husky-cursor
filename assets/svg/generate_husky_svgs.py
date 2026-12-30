"""Parametric Siberian Husky pure-SVG icon pack generator (SSOT palette)."""
from pathlib import Path

OUT = Path(__file__).resolve().parent

PALETTE = {
    "obsidian": "#12151B",
    "surface": "#1A1E26",
    "charcoal": "#252A32",
    "charcoal_hi": "#343B46",
    "ink": "#1A1F26",
    "snow": "#F4F6F9",
    "snow_mid": "#DCE2EA",
    "ice": "#4DC3FF",
    "ice_deep": "#1D6FA5",
    "amber": "#E5B437",
    "bone": "#F2EEE0",
    "bone_shade": "#D8CEB6",
    "kibble": "#A8743B",
}

def write_svg(name: str, body: str) -> Path:
    svg = (
        '<?xml version="1.0" encoding="UTF-8"?>\n'
        '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 128 128" width="128" height="128" data-va="VA-04">\n'
        f"{body}\n"
        "</svg>\n"
    )
    p = OUT / name
    p.write_text(svg, encoding="utf-8")
    return p

def main() -> None:
    p = PALETTE
    write_svg(
        "husky_logo.svg",
        f"""  <defs>
    <radialGradient id="hk-bg" cx="50%" cy="42%" r="58%">
      <stop offset="0%" stop-color="{p['charcoal_hi']}"/>
      <stop offset="100%" stop-color="{p['obsidian']}"/>
    </radialGradient>
    <linearGradient id="hk-fur" x1="0%" y1="0%" x2="0%" y2="100%">
      <stop offset="0%" stop-color="{p['charcoal_hi']}"/>
      <stop offset="100%" stop-color="{p['charcoal']}"/>
    </linearGradient>
    <linearGradient id="hk-snow" x1="0%" y1="0%" x2="0%" y2="100%">
      <stop offset="0%" stop-color="{p['snow']}"/>
      <stop offset="100%" stop-color="{p['snow_mid']}"/>
    </linearGradient>
  </defs>
  <rect x="6" y="6" width="116" height="116" rx="28" fill="url(#hk-bg)" stroke="{p['ice']}" stroke-opacity="0.35" stroke-width="2"/>
  <path d="M30 56 L22 20 L52 40 Z" fill="url(#hk-fur)" stroke="{p['ink']}" stroke-width="2.2" stroke-linejoin="round"/>
  <path d="M98 56 L106 20 L76 40 Z" fill="url(#hk-fur)" stroke="{p['ink']}" stroke-width="2.2" stroke-linejoin="round"/>
  <path d="M34 48 L29 29 L46 41 Z" fill="{p['snow_mid']}" opacity="0.65"/>
  <path d="M94 48 L99 29 L82 41 Z" fill="{p['snow_mid']}" opacity="0.65"/>
  <path d="M24 66 C24 44, 42 32, 64 32 C86 32, 104 44, 104 66 C104 90, 86 104, 64 104 C42 104, 24 90, 24 66 Z" fill="url(#hk-fur)" stroke="{p['ink']}" stroke-width="2.4"/>
  <path d="M64 42 C58 58, 42 62, 34 74 C36 92, 48 102, 64 102 C80 102, 92 92, 94 74 C86 62, 70 58, 64 42 Z" fill="url(#hk-snow)"/>
  <circle cx="46" cy="66" r="7.5" fill="{p['ice']}"/>
  <circle cx="46" cy="66" r="3.4" fill="{p['ink']}"/>
  <circle cx="44" cy="64" r="1.5" fill="{p['snow']}"/>
  <circle cx="82" cy="66" r="7.5" fill="{p['amber']}"/>
  <circle cx="82" cy="66" r="3.4" fill="{p['ink']}"/>
  <circle cx="80" cy="64" r="1.5" fill="{p['snow']}"/>
  <ellipse cx="64" cy="80" rx="8.5" ry="6" fill="{p['ink']}"/>
  <path d="M56 89 Q64 95 72 89" fill="none" stroke="{p['ink']}" stroke-width="2.4" stroke-linecap="round"/>""",
    )

    write_svg(
        "recycle_empty.svg",
        f"""  <defs>
    <linearGradient id="re-bowl" x1="0%" y1="0%" x2="0%" y2="100%">
      <stop offset="0%" stop-color="{p['charcoal_hi']}"/>
      <stop offset="100%" stop-color="{p['charcoal']}"/>
    </linearGradient>
    <linearGradient id="re-rim" x1="0%" y1="0%" x2="100%" y2="0%">
      <stop offset="0%" stop-color="{p['snow_mid']}"/>
      <stop offset="50%" stop-color="{p['snow']}"/>
      <stop offset="100%" stop-color="{p['snow_mid']}"/>
    </linearGradient>
  </defs>
  <path d="M22 58 L14 102 C14 108, 22 112, 64 112 C106 112, 114 108, 114 102 L106 58 Z" fill="url(#re-bowl)" stroke="{p['ink']}" stroke-width="2.6" stroke-linejoin="round"/>
  <path d="M19 80 Q64 88 109 80 L111 88 Q64 96 17 88 Z" fill="{p['ice']}" opacity="0.9"/>
  <ellipse cx="64" cy="58" rx="42" ry="13" fill="url(#re-rim)" stroke="{p['ink']}" stroke-width="2.2"/>
  <ellipse cx="64" cy="58" rx="31" ry="8" fill="{p['obsidian']}"/>""",
    )

    write_svg(
        "recycle_full.svg",
        f"""  <defs>
    <linearGradient id="rf-bowl" x1="0%" y1="0%" x2="0%" y2="100%">
      <stop offset="0%" stop-color="{p['charcoal_hi']}"/>
      <stop offset="100%" stop-color="{p['charcoal']}"/>
    </linearGradient>
    <linearGradient id="rf-bone" x1="0%" y1="0%" x2="0%" y2="100%">
      <stop offset="0%" stop-color="{p['bone']}"/>
      <stop offset="100%" stop-color="{p['bone_shade']}"/>
    </linearGradient>
  </defs>
  <path d="M22 58 L14 102 C14 108, 22 112, 64 112 C106 112, 114 108, 114 102 L106 58 Z" fill="url(#rf-bowl)" stroke="{p['ink']}" stroke-width="2.6" stroke-linejoin="round"/>
  <path d="M19 80 Q64 88 109 80 L111 88 Q64 96 17 88 Z" fill="{p['ice']}" opacity="0.9"/>
  <ellipse cx="64" cy="58" rx="42" ry="13" fill="{p['snow']}" stroke="{p['ink']}" stroke-width="2.2"/>
  <ellipse cx="64" cy="58" rx="31" ry="8" fill="{p['kibble']}"/>
  <g transform="rotate(-14 64 42)">
    <rect x="40" y="36" width="48" height="12" rx="5" fill="url(#rf-bone)" stroke="{p['ink']}" stroke-width="2"/>
    <circle cx="38" cy="36" r="7.5" fill="url(#rf-bone)" stroke="{p['ink']}" stroke-width="2"/>
    <circle cx="38" cy="48" r="7.5" fill="url(#rf-bone)" stroke="{p['ink']}" stroke-width="2"/>
    <circle cx="90" cy="36" r="7.5" fill="url(#rf-bone)" stroke="{p['ink']}" stroke-width="2"/>
    <circle cx="90" cy="48" r="7.5" fill="url(#rf-bone)" stroke="{p['ink']}" stroke-width="2"/>
  </g>""",
    )

    write_svg(
        "this_pc.svg",
        f"""  <defs>
    <linearGradient id="tp-screen" x1="0%" y1="0%" x2="100%" y2="100%">
      <stop offset="0%" stop-color="#1E3046"/>
      <stop offset="100%" stop-color="{p['obsidian']}"/>
    </linearGradient>
    <linearGradient id="tp-frame" x1="0%" y1="0%" x2="0%" y2="100%">
      <stop offset="0%" stop-color="{p['charcoal_hi']}"/>
      <stop offset="100%" stop-color="{p['charcoal']}"/>
    </linearGradient>
  </defs>
  <rect x="53" y="90" width="22" height="16" rx="3" fill="url(#tp-frame)" stroke="{p['ink']}" stroke-width="2"/>
  <rect x="34" y="102" width="60" height="10" rx="5" fill="url(#tp-frame)" stroke="{p['ink']}" stroke-width="2"/>
  <rect x="10" y="18" width="108" height="74" rx="12" fill="url(#tp-frame)" stroke="{p['ink']}" stroke-width="2.6"/>
  <rect x="18" y="26" width="92" height="56" rx="7" fill="url(#tp-screen)"/>
  <path d="M48 54 L44 35 L58 46 Z" fill="{p['ice']}"/>
  <path d="M80 54 L84 35 L70 46 Z" fill="{p['ice']}"/>
  <ellipse cx="64" cy="58" rx="19" ry="15" fill="{p['ice']}"/>
  <circle cx="57" cy="57" r="3" fill="{p['snow']}"/>
  <circle cx="71" cy="57" r="3" fill="{p['amber']}"/>""",
    )

    write_svg(
        "husky_folder.svg",
        f"""  <defs>
    <linearGradient id="hf-body" x1="0%" y1="0%" x2="0%" y2="100%">
      <stop offset="0%" stop-color="{p['charcoal_hi']}"/>
      <stop offset="100%" stop-color="{p['charcoal']}"/>
    </linearGradient>
  </defs>
  <path d="M12 34 C12 28, 17 24, 23 24 L46 24 L56 36 L105 36 C111 36, 116 41, 116 47 L116 96 C116 102, 111 107, 105 107 L23 107 C17 107, 12 102, 12 96 Z" fill="url(#hf-body)" stroke="{p['ink']}" stroke-width="2.6" stroke-linejoin="round"/>
  <rect x="12" y="38" width="104" height="7" fill="{p['ice']}"/>
  <path d="M49 72 L45 55 L58 65 Z" fill="{p['snow']}"/>
  <path d="M79 72 L83 55 L70 65 Z" fill="{p['snow']}"/>
  <ellipse cx="64" cy="76" rx="18" ry="14" fill="{p['snow']}"/>
  <circle cx="57" cy="75" r="2.8" fill="{p['ice']}"/>
  <circle cx="71" cy="75" r="2.8" fill="{p['amber']}"/>""",
    )

    print(f"Generated 5 pure-SVG assets in {OUT}")

if __name__ == "__main__":
    main()
