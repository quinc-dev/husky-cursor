// Analytic 2.5D capsule-SDF Husky & Pet Cursor shader (HLSL, vs_4_0 / ps_4_0).
// Features: Siberian Husky mask + heterochromia, crisp ink outline, diegetic state FX (Zzz / Stars / Hearts / Tap ring).
struct Prim { float4 a, b, sh, up, info; };
struct U {
    float4 view, headC, headF, headL, headU;
    float4 fur, fur2, eye, pupil, outline, lineC, inner, acc;
    float4 p1, p2, p3, fx;
};
cbuffer C0 : register(b0) { U u; };
cbuffer C1 : register(b1) { Prim pr[100]; };

float4 vs(uint i : SV_VertexID) : SV_Position {
    float2 p = float2(i & 2, (i << 1) & 2);
    return float4(p * 2 - 1, 0, 1);
}

float cross2(float2 a, float2 b) { return a.x * b.y - a.y * b.x; }

float cone(float2 p, float2 a, float2 b, float ra, float rb) {
    float2 ba = b - a;
    float l2 = dot(ba, ba), dr = ra - rb;
    if (l2 <= dr * dr + 1e-4) return min(length(p - a) - ra, length(p - b) - rb);
    float l = sqrt(l2);
    float2 d = ba / l, q = p - a;
    float2 w = float2(abs(cross2(d, q)), dot(d, q));
    float s = dr / l, c = sqrt(1 - s * s), k = dot(w, float2(-s, c));
    if (k < 0) return length(w) - ra;
    if (k > c * l) return length(w - float2(0, l)) - rb;
    return dot(w, float2(c, s)) - ra;
}

float smin(float a, float b, float k) {
    if (k < .01) return min(a, b);
    float h = max(k - abs(a - b), 0.0) / k;
    return min(a, b) - h * h * k * .25;
}

float cover(float d, float aa) { return clamp(.5 - d / aa, 0.0, 1.0); }
float hash(float2 p) { return frac(sin(dot(p, float2(41.3, 289.1))) * 43758.5); }

float sdSegment(float2 p, float2 a, float2 b) {
    float2 pa = p - a, ba = b - a;
    float h = clamp(dot(pa, ba) / max(dot(ba, ba), 1e-4), 0.0, 1.0);
    return length(pa - ba * h);
}

// 4-point orbiting dizzy star SDF
float sdStar4(float2 p, float r) {
    p = abs(p);
    float k = 0.34;
    float d1 = sdSegment(p, float2(0, r), float2(r * k, r * k));
    float d2 = sdSegment(p, float2(r, 0), float2(r * k, r * k));
    float inside = (p.x + p.y < r * (1.0 + k) * 0.55 && p.x < r && p.y < r && (p.x * (1.0 - k) + p.y * k) < r * k + 0.01) ? -1.0 : 1.0;
    return min(d1, d2) * inside - r * 0.05;
}

// Simple crisp heart SDF for purr / happy state
float sdHeart(float2 p, float s) {
    p /= s;
    p.x = abs(p.x);
    p.y += 0.35;
    if (p.y + p.x > 1.0)
        return (length(p - float2(0.25, 0.75)) - 0.353553) * s;
    float d = min(dot(p - float2(0.0, 1.0), p - float2(0.0, 1.0)),
                  dot(p - 0.5 * max(p.x + p.y, 0.0), p - 0.5 * max(p.x + p.y, 0.0)));
    return sqrt(d) * sign(p.x - p.y) * s;
}

// Crisp SDF letter 'Z' for sleep state
float sdZ(float2 p, float s) {
    p /= s;
    float top = sdSegment(p, float2(-0.55, 0.65), float2(0.55, 0.65));
    float diag = sdSegment(p, float2(0.55, 0.65), float2(-0.55, -0.65));
    float bot = sdSegment(p, float2(-0.55, -0.65), float2(0.55, -0.65));
    return (min(top, min(diag, bot)) - 0.16) * s;
}

float4 over(float4 dst, float3 rgb, float a) {
    a = clamp(a, 0.0, 1.0);
    return float4(dst.rgb * (1.0 - a) + rgb * a, dst.a * (1.0 - a) + a);
}

float4 shade(float2 at) {
    float s = u.view.x, aa = 1.25 / s;
    float2 p = float2(at.x, u.view.y - at.y) / s;
    int n = int(u.view.z);
    float D = 1e3, best = -1e4, nearest = 1e3, S = 1e3;
    float dh = 1e3, headZ = -1e4, dl = 1e3, legZ = -1e4;
    float dEar = 1e3, dEar2 = 1e3, contact = 1e3;
    int win = 0, nearIdx = 0;
    float wt = 0, nt = 0;
    float3 nrm = float3(0, 0, 1);

    [loop] for (int i = 0; i < n; i++) {
        Prim q = pr[i];
        float d = cone(p, q.a.xy, q.b.xy, q.a.w, q.b.w);
        D = smin(D, d, q.up.w);
        float2 ba = q.b.xy - q.a.xy;
        float t = clamp(dot(p - q.a.xy, ba) / max(dot(ba, ba), 1e-3), 0.0, 1.0);
        float r = lerp(q.a.w, q.b.w, t), z = lerp(q.a.z, q.b.z, t);
        int part = int(q.info.x);
        if (d < nearest) { nearest = d; nearIdx = i; nt = t; }
        if (d < 0) {
            float2 off = p - lerp(q.a.xy, q.b.xy, t);
            float h = sqrt(max(r * r - dot(off, off), 0.0));
            float zz = z + h;
            if (zz > best) { best = zz; win = i; wt = t; nrm = float3(off, h) / r; }
        }
        if (part == 2) { if (d < dh) { dh = d; headZ = z; } }
        if ((part == 4 || part == 6) && d > 0 && d < dl) { dl = d; legZ = z; }
        if (part == 8) { if (q.info.w > 0) dEar = min(dEar, d); else dEar2 = min(dEar2, d); }
        float2 gy = float2(1, 2.1);
        float ds = cone(p * gy, q.sh.xy * gy, q.sh.zw * gy, q.a.w * .85, q.b.w * .85);
        S = smin(S, ds, 6);
        if (part == 7) contact = min(contact, ds);
    }

    if (best < -9e3) { win = nearIdx; wt = nt; }
    Prim w = pr[win];
    int part = int(w.info.x), pat = int(u.p1.x);
    float T = lerp(w.info.y, w.info.z, wt), dorsal = dot(nrm, w.up.xyz);
    float3 vF = u.headF.xyz, vL = u.headL.xyz, vU = u.headU.xyz;
    float2 hq = (p - u.headC.xy) / u.headC.w;
    float hh = 1 - dot(hq, hq);
    float3 hv = float3(hq, sqrt(max(hh, 0.0)));
    float f = dot(hv, vF), l = dot(hv, vL), uu = dot(hv, vU);
    bool isHead = part == 2 || part == 12;

    float3 col = u.fur.rgb;
    float m = 0;
    if (part <= 9 || part == 12) {
        if (pat == 1) {
            float wv = .04 * sin(dorsal * 5);
            if (part == 0 || part == 1) {
                float b = abs(frac((T + (part == 1 ? .1 : 0.0) + wv) * 3.4) - .5) * 2;
                m = smoothstep(0.0, .12, b - lerp(1.02, .60, clamp(dorsal * .75 + .55, 0.0, 1.0)));
            } else if (part == 9) {
                float b = abs(frac(T * 5.5) - .5) * 2;
                m = smoothstep(.0, .15, b - .5);
            } else if (part >= 3 && part <= 6) {
                float b = abs(frac(T * 4 + .2) - .5) * 2;
                m = smoothstep(.0, .15, b - .72) * step(.2, T);
            } else if (part == 2 && hh > 0) {
                [unroll] for (int k = -1; k <= 1; k++) {
                    float len = k == 0 ? .30 : .42;
                    m = max(m, (1 - smoothstep(.03, .065, abs(l - k * .2))) * smoothstep(len, len + .08, uu));
                }
                if (abs(l) > .72) m = max(m, 1 - smoothstep(.03, .06, min(abs(uu - .02), abs(uu + .24))));
            }
        } else if (pat == 2) {
            if (part == 0) m = smoothstep(.12, .2, -dorsal - .1);
            if (part == 1) m = smoothstep(.0, .1, -dorsal - .15);
            if (part == 7) m = 1;
            if (part == 4 || part == 6) m = smoothstep(.72, .76, T);
            if (part == 9) m = smoothstep(.74, .76, T);
            if (part == 2 && hh > 0 && f > 0) {
                m = max(
                    smoothstep(.0, .06, .50 - length(float2(l * .95, uu + .52))),
                    smoothstep(0.0, .03, .10 - abs(l) - max(0.0, uu) * .12) * step(uu, .7) * step(-.5, uu) * (u.p3.z == 1 ? 0.0 : 1.0)
                );
            }
            if (part == 12) m = step(dorsal, .25);
        } else if (pat == 3) {
            if (part == 0) m = step(.42, sin(T * 6.5 + 1.2) * .7 + dorsal * .75);
            if (part == 2 && hh > 0) m = step(.0, l * 1.1 + uu * .55 - .28 + .06 * sin(uu * 9));
            if (part == 8) m = w.info.w > 0 ? 1 : 0;
            if (part == 9) m = step(.35, T);
            if (part == 5) m = step(T, .3);
        } else if (pat == 4) {
            if (part >= 7 && part <= 9) m = 1;
            if (part == 4 || part == 6) m = smoothstep(.45, 1.0, T);
            if (part == 2 && hh > 0) m = 1 - smoothstep(.45, .95, length(float2(l, uu + .22)) + (f < 0 ? 1.0 : 0.0));
            if (part == 12) m = 1;
        } else if (pat == 5) {
            float2 g = part == 2 ? float2(l, uu) * 2.6 + 7 : float2(T * 4 + part * 3.1, dorsal * 2.1 + 9);
            float2 c = floor(g), o = frac(g) - .5;
            float r = hash(c);
            m = r > .3 ? 1 - smoothstep(.2, .28, length(o - (r - .5) * .3)) : 0;
            if (part == 2 && f > .3 && uu < .25) m = 0;
            if (part == 7) m = 0;
        } else if (pat == 6) {
            // Iconic Plush Siberian Husky (matching Sếp's photo):
            // - Soft wolf-gray head/ears/shoulders
            // - Snow-white puffy snout, cheeks, lower jaw, paws, belly, tail
            // - Crisp vertical white nose blaze + 2 floating teardrop white eyebrow spots!
            // - Optional soft black plush shirt band on torso (u.p3.w > 0.5)
            if (part == 0) m = smoothstep(.05, .20, -dorsal + .02);
            if (part == 1) m = smoothstep(.00, .14, -dorsal + .16);
            if (part == 3 || part == 5) m = smoothstep(.10, .42, T);
            if (part == 4 || part == 6 || part == 7) m = 1.0;
            if (part == 9) m = 1.0; // full fluffy snow-white tail!
            if (part == 12) m = 1.0; // big puffy white snout!
            if (part == 2 && hh > 0 && f > -0.18) {
                // Wide snow-white lower face / cheeks wrapping beneath the eyes
                float lowerCheeks = smoothstep(.0, .05, .04 - (uu + 0.16 - abs(l) * 0.08));
                // Crisp narrow vertical white blaze between eyes up the forehead
                float blaze = smoothstep(.0, .035, .105 - abs(l) + max(0.0, 0.18 - uu) * 0.25) * step(uu, .66) * step(-.28, uu);
                // Two signature white slanted teardrop eyebrow patches above the eyes!
                float2 bp = float2((abs(l) - 0.42) * 0.92 + (uu - 0.42) * 0.35, (uu - 0.42) * 1.15 - (abs(l) - 0.42) * 0.28);
                float brows = smoothstep(.0, .035, 0.155 - length(bp / float2(1.45, 0.62)));
                m = max(lowerCheeks, max(blaze, brows));
            }
        }
        col = lerp(col, u.fur2.rgb, clamp(m, 0.0, 1.0));
        // Optional iconic soft black plush shirt band on torso (part == 0)
        if (pat == 6 && u.p3.w > 0.5 && (part == 0 || (part == 1 && T < 0.28))) {
            float shirtMask = (part == 0) ? (smoothstep(0.05, 0.14, T) * smoothstep(0.95, 0.85, T)) : 1.0;
            col = lerp(col, u.acc.rgb, shirtMask);
        }
        if (u.p3.z == 1 && part == 7) col = u.inner.rgb;
        if (u.p3.z == 3 && part == 12) col = u.fur2.rgb;
        if (part == 8 && u.p3.z != 4) {
            float d = w.info.w > 0 ? dEar : dEar2;
            float low = u.p3.z == 3 ? 1.0 : smoothstep(.08, .42, T);
            col = lerp(col, u.inner.rgb, cover(d + 2.4, aa * 2) * smoothstep(.10, .35, vF.z) * low);
        }
    } else if (part == 10) {
        col = u.acc.rgb * lerp(.86, 1.0, clamp(nrm.y + .7, 0.0, 1.0));
    } else if (part == 11) {
        col = float3(.985, .98, .96) * lerp(.9, 1.0, clamp(nrm.y + .8, 0.0, 1.0));
    }

    col *= lerp(float3(.93, .91, .89), (float3)(1), smoothstep(-3.0, -.6, (p.y - u.headC.y) / u.headC.w));

    if (!isHead && part != 8 && part < 10 && headZ > best && dh > 0) {
        col = lerp(col, u.lineC.rgb, cover(abs(dh - .5) - .3, aa) * .80 * smoothstep(.12, .4, vF.z) * smoothstep(-.35, .75, dot(normalize(p - u.headC.xy), normalize(float2(-vF.x, -.45)))));
    }
    if (part < 8 && !isHead && legZ + 2 > best && dl < 2) {
        col = lerp(col, u.lineC.rgb, cover(abs(dl - .4) - .25, aa) * .50);
    }

    if (isHead && hh > 0 && f > 0) {
        float es = .245 * u.p2.w, ex = .43;
        float2 e = float2(abs(l) - ex, uu - .03) / es;
        float fw = max(aa / u.headC.w / es * 1.1 / max(.3, abs(f)), .02);
        // Optional heterochromia for Siberian Husky (ice blue + warm amber)
        float3 eyeCol = (u.fx.z > 0.5 && l >= 0.0) ? float3(0.90, 0.63, 0.22) : u.eye.rgb;
        if (abs(l) < 1) {
            int mode = int(u.p1.z);
            float open = u.p1.w;
            if (mode == 0 && open < .25) mode = 2;
            if (mode == 0) {
                if (u.p3.z == 5) {
                    // Iconic grumpy half-lidded Plush Husky eyes (slanted angry/unimpressed V-lid + blue iris + crisp white sclera!)
                    float2 eg = float2(e.x, e.y / lerp(.35, 1.0, open));
                    // Rounded almond base
                    float dEye = length(float2(eg.x * 0.85, eg.y * 1.15)) - 1.02;
                    // Diagonal slanted upper eyelid dipping toward the nose bridge!
                    float lid = eg.y - (0.08 + abs(e.x + 0.55) * 0.38 - 0.16);
                    // Wait: e.x is already mirrored via abs(l); positive e.x is outer edge, negative e.x is inner bridge.
                    float slant = eg.y - (0.14 + e.x * 0.44);
                    float dShape = max(dEye, slant);
                    float dRim = abs(dShape) - 0.10;
                    // White sclera
                    col = lerp(col, float3(0.98, 0.99, 1.00), cover(dShape, fw));
                    // Blue iris tucked slightly toward the top/center
                    float2 ic = eg - float2(-0.08, -0.02);
                    float rIris = length(ic);
                    col = lerp(col, eyeCol, cover(max(dShape, rIris - 0.62), fw));
                    col = lerp(col, u.pupil.rgb, cover(max(dShape, rIris - 0.34), fw));
                    // Crisp white glint
                    col = lerp(col, float3(1.0, 1.0, 1.0), cover(max(dShape, length(ic - float2(-0.18, 0.16)) - 0.14), fw));
                    // Bold clean eyeliner outline around the half-lidded eye
                    col = lerp(col, u.pupil.rgb, cover(dRim, fw));
                } else {
                    float2 g = float2(e.x, e.y / lerp(.4, 1.0, open));
                    float r = length(g);
                    col = lerp(col, u.pupil.rgb, cover(r - 1.08, fw));
                    col = lerp(col, eyeCol, cover(r - 0.94, fw));
                    col = lerp(col, u.pupil.rgb, cover(r - u.p3.y * 0.92, fw));
                    float gl = u.p3.y > .8 ? .24 : .18;
                    col = lerp(col, (float3)(1), cover(length(g - float2(-.24, .30)) - gl, fw));
                }
            } else if (mode == 3) {
                // High-contrast spinning dizzy spiral eyes
                float r = length(e);
                float a = atan2(e.y, e.x) / 6.28318 * (l > 0 ? 1 : -1);
                float sp = abs(frac(r * 2.3 - a - u.view.w * 2.2) - .5) * 2;
                col = lerp(col, float3(1.0, 0.97, 0.88), cover(r - 1.12, fw));
                col = lerp(col, float3(0.12, 0.14, 0.18), cover(r - 1.06, fw) * smoothstep(.32, .56, sp));
            } else {
                float sg = mode == 1 ? 1 : -1;
                float2 g = float2(e.x, (e.y * sg + .38));
                float arc = max(abs(length(g) - 0.92) - .23, -(g.y - .18));
                float3 ec = (dot(abs(u.eye.rgb - u.fur.rgb), (float3)(1)) > .5 && u.p3.y < .8) ? eyeCol : u.pupil.rgb;
                if (dot(abs(ec - u.fur.rgb), (float3)(1)) < .3) ec = u.pupil.rgb;
                if (u.p3.z == 5) ec = float3(0.08, 0.11, 0.16);
                col = lerp(col, ec, cover(arc, fw));
            }
        }
        float fa = aa / u.headC.w * 1.2;
        if (u.p2.x > .03) {
            float k = u.p2.x;
            float2 g = float2(l, uu + .42);
            float mth = max(length(g / float2(.20, .30 * k)) - 1, (g.y - .12 * k) / .2) * .2;
            col = lerp(col, float3(.66, .13, .18), cover(mth, fa));
            col = lerp(col, float3(.95, .50, .52), cover(max(mth, (length((g + float2(0, .22 * k)) / float2(.13, .12)) - 1) * .12), fa));
            float tooth = max(abs(abs(l) - .09) - .035 * clamp((g.y + .02) / (.12 * k), 0.0, 1.0), -g.y - .02);
            col = lerp(col, (float3)(1), cover(max(tooth, mth), fa) * step(.4, k));
        }
        if (u.p2.y >= 0) {
            float2 g = float2(l, uu - .52);
            float r = length(g), a = atan2(g.x, g.y) / 6.28318;
            float cell = floor(a * 8 + .5), ca = cell / 8 * 6.28318;
            float2 c = float2(sin(ca), cos(ca)) * .155;
            float on = frac(cell / 8 - u.p2.y);
            float3 sc = dot(u.fur.rgb, (float3)(.33)) > .5 ? (float3)(.1) : (float3)(1);
            col = lerp(col, sc, cover(length(g - c) - .036, fa) * lerp(.15, 1.0, on * on) * step(r, .3));
        }
    }

    if ((u.p2.z > 0 || u.p3.z == 1 || u.p3.z == 4 || u.p3.z == 5) && isHead && vF.z > -.25) {
        float reach = u.p3.z == 1 ? 1.34 : (u.p3.z == 4 ? 1.36 : (u.p3.z == 5 ? 1.15 : (u.p3.z == 3 ? 1.12 : .97)));
        float2 c = u.headC.xy + (vF.xy * reach - vU.xy * (u.p3.z == 5 ? .20 : (reach > 1.05 ? .24 : .26))) * u.headC.w;
        float2 g = (p - c) / u.headC.w;
        float3 nc = (reach > 1.05) ? float3(.08, .08, .10) : float3(.93, .50, .55);
        float w2 = (u.p3.z == 5 ? .23 : (reach > 1.05 ? .16 : .085)) * max(.55, abs(vF.z));
        float h2 = u.p3.z == 5 ? .17 : (reach > 1.05 ? .11 : .06);
        col = lerp(col, nc, cover((length(g / float2(w2, h2)) - 1) * h2, aa / u.headC.w));
        if (u.p3.z == 5) {
            // Cute grumpy inverted-T plush mouth line directly under the big button nose!
            float2 mq = float2(dot(g, vL.xy), dot(g, vU.xy));
            float philtrum = sdSegment(mq, float2(0.0, -0.14), float2(0.0, -0.34)) - 0.022;
            float frownL = sdSegment(mq, float2(0.0, -0.34), float2(-0.18, -0.44)) - 0.022;
            float frownR = sdSegment(mq, float2(0.0, -0.34), float2(0.18, -0.44)) - 0.022;
            float dMouth = min(philtrum, min(frownL, frownR));
            col = lerp(col, float3(0.09, 0.10, 0.13), cover(dMouth, aa / u.headC.w));
        }
    }

    float inside = cover(D, aa), ow = u.p1.y, rim = cover(D - ow, aa);
    float shadow = u.p3.x * (.85 * smoothstep(9.0, -12.0, S) + .75 * smoothstep(8.0, -5.0, contact));
    float halo = u.fx.w * smoothstep(ow + 2.5, ow, D);
    float4 c = float4(0, 0, 0, max(shadow, halo));
    c = c * (1 - rim) + float4(u.outline.rgb, 1) * rim;
    c = c * (1 - inside) + float4(col, 1) * inside;

    // --- Diegetic floating state FX (zero extra OS windows!) ---
    int fxKind = int(u.fx.x + 0.5);
    float ft = u.fx.y;
    float2 anchor = u.headC.xy + float2(0.0, u.headC.w * 1.45);
    if (fxKind == 1) {
        // Sleep: rising crisp Z + z
        float p1 = frac(ft * 0.45);
        float p2 = frac(ft * 0.45 + 0.5);
        float2 c1 = anchor + float2(16.0 + sin(p1 * 6.28) * 5.0, p1 * 48.0);
        float2 c2 = anchor + float2(26.0 + sin(p2 * 6.28 + 1.5) * 4.0, p2 * 44.0 + 4.0);
        float dz1 = sdZ(p - c1, 9.0 + p1 * 4.0);
        float dz2 = sdZ(p - c2, 6.5 + p2 * 3.0);
        float a1 = sin(p1 * 3.14159);
        float a2 = sin(p2 * 3.14159);
        c = over(c, float3(0.14, 0.22, 0.34), cover(dz1 - 1.8, aa) * a1 * 0.9);
        c = over(c, float3(0.55, 0.78, 1.00), cover(dz1, aa) * a1);
        c = over(c, float3(0.14, 0.22, 0.34), cover(dz2 - 1.5, aa) * a2 * 0.9);
        c = over(c, float3(0.75, 0.89, 1.00), cover(dz2, aa) * a2);
    } else if (fxKind == 2) {
        // Dizzy: 3 orbiting golden 4-point stars circling above the head!
        float2 sc = u.headC.xy + float2(0.0, u.headC.w * 1.05);
        [unroll] for (int k = 0; k < 3; k++) {
            float ang = ft * 4.2 + k * 2.09439;
            float2 sp = sc + float2(cos(ang) * 32.0, sin(ang) * 10.0 + 6.0);
            float dStar = sdStar4(p - sp, 7.5 + sin(ang) * 1.5);
            c = over(c, float3(0.24, 0.16, 0.05), cover(dStar - 1.8, aa));
            c = over(c, float3(1.00, 0.84, 0.20), cover(dStar, aa));
        }
    } else if (fxKind == 3) {
        // Purr / Happy: 2 rising rose hearts
        float p1 = frac(ft * 0.75);
        float p2 = frac(ft * 0.75 + 0.5);
        float2 h1 = anchor + float2(-14.0 + sin(p1 * 6.28) * 6.0, p1 * 44.0);
        float2 h2 = anchor + float2(14.0 + sin(p2 * 6.28 + 1.0) * 6.0, p2 * 40.0 + 6.0);
        float dh1 = sdHeart(p - h1, 10.0);
        float dh2 = sdHeart(p - h2, 8.0);
        float a1 = sin(p1 * 3.14159);
        float a2 = sin(p2 * 3.14159);
        c = over(c, float3(0.32, 0.08, 0.14), cover(dh1 - 1.6, aa) * a1 * 0.9);
        c = over(c, float3(0.96, 0.34, 0.48), cover(dh1, aa) * a1);
        c = over(c, float3(0.32, 0.08, 0.14), cover(dh2 - 1.4, aa) * a2 * 0.9);
        c = over(c, float3(1.00, 0.52, 0.62), cover(dh2, aa) * a2);
    } else if (fxKind == 4) {
        // Click / Paw-tap expanding ripple ring near the paws
        float prog = clamp(ft / 0.38, 0.0, 1.0);
        float2 rc = float2(120.0, 56.0);
        float ringR = 14.0 + prog * 34.0;
        float dr = abs(length((p - rc) * float2(1.0, 1.8)) - ringR) - 2.4 * (1.0 - prog);
        c = over(c, float3(0.30, 0.78, 1.00), cover(dr, aa) * (1.0 - prog) * 0.85);
    }

    return c;
}

float4 fs(float4 pos : SV_Position) : SV_Target {
    float4 c = shade(pos.xy);
    float3 e = fwidth(c.rgb);
    if (max(e.x, max(e.y, e.z)) < .06) return c;
    return (
        shade(pos.xy + float2(-.125, -.375)) +
        shade(pos.xy + float2(.375, -.125)) +
        shade(pos.xy + float2(-.375, .125)) +
        shade(pos.xy + float2(.125, .375))
    ) * .25;
}
