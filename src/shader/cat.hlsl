// Analytic 2.5D capsule-SDF Plush Husky shader (HLSL, vs_4_0 / ps_4_0).
// v0.5: Softmax Z-blended fur colors & normals across overlapping joints (zero jagged 1px swaps!),
//       continuous torso-space plush shirt, clean suppressed creases, floating dizzy stars above head+body.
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

float sdSegment(float2 p, float2 a, float2 b) {
    float2 pa = p - a, ba = b - a;
    float h = clamp(dot(pa, ba) / max(dot(ba, ba), 1e-4), 0.0, 1.0);
    return length(pa - ba * h);
}

float sdStar4(float2 p, float r) {
    p = abs(p);
    float k = 0.34;
    float d1 = sdSegment(p, float2(0, r), float2(r * k, r * k));
    float d2 = sdSegment(p, float2(r, 0), float2(r * k, r * k));
    float inside = (p.x + p.y < r * (1.0 + k) * 0.55 && p.x < r && p.y < r && (p.x * (1.0 - k) + p.y * k) < r * k + 0.01) ? -1.0 : 1.0;
    return min(d1, d2) * inside - r * 0.05;
}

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

// Compute the fur white-mask `m` for a single primitive hit so we can smoothly blend across overlapping parts.
float coatMask(int part, float T, float dorsal, float f, float l, float uu, float hh) {
    float m = 0.0;
    if (part == 0) m = smoothstep(-0.08, 0.24, -dorsal + 0.04);
    else if (part == 1) m = smoothstep(-0.10, 0.20, -dorsal + 0.14);
    else if (part == 3 || part == 5) m = smoothstep(0.06, 0.55, T);
    else if (part == 4 || part == 6 || part == 7) m = 1.0;
    else if (part == 9) m = 1.0;  // snow-white fluffy plush tail
    else if (part == 12) m = 1.0; // snow-white puffy snout
    else if (part == 2 && hh > 0.0 && f > -0.22) {
        // Wide snow-white lower face / cheeks wrapping beneath eyes
        float lowerCheeks = smoothstep(-0.03, 0.07, 0.04 - (uu + 0.16 - abs(l) * 0.08));
        // Crisp narrow vertical white blaze up the forehead
        float blaze = smoothstep(0.0, 0.04, 0.105 - abs(l) + max(0.0, 0.18 - uu) * 0.24) * step(uu, 0.66) * step(-0.28, uu);
        // Two signature slanted white teardrop eyebrow spots
        float2 bp = float2((abs(l) - 0.42) * 0.92 + (uu - 0.42) * 0.35, (uu - 0.42) * 1.15 - (abs(l) - 0.42) * 0.28);
        float brows = smoothstep(0.0, 0.04, 0.155 - length(bp / float2(1.45, 0.62)));
        m = max(lowerCheeks, max(blaze, brows));
    }
    return clamp(m, 0.0, 1.0);
}

float4 shade(float2 at) {
    float s = u.view.x, aa = 1.25 / s;
    float2 p = float2(at.x, u.view.y - at.y) / s;
    int n = int(u.view.z);

    float D = 1e3, best = -1e4, nearest = 1e3, S = 1e3;
    float dEar = 1e3, dEar2 = 1e3, contact = 1e3, maxBodyY = 0.0;
    int win = 0, nearIdx = 0;
    float wt = 0, nt = 0;

    // Pass 1: Unified smooth silhouette SDF `D`, shadow `S`, ear SDFs, maxBodyY, and winning height `best`.
    [loop] for (int i = 0; i < n; i++) {
        Prim q = pr[i];
        maxBodyY = max(maxBodyY, max(q.a.y + q.a.w, q.b.y + q.b.w));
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
            if (zz > best) { best = zz; win = i; wt = t; }
        }
        if (part == 8) { if (q.info.w > 0) dEar = min(dEar, d); else dEar2 = min(dEar2, d); }
        float2 gy = float2(1, 2.1);
        float ds = cone(p * gy, q.sh.xy * gy, q.sh.zw * gy, q.a.w * .85, q.b.w * .85);
        S = smin(S, ds, 6);
        if (part == 7) contact = min(contact, ds);
    }

    if (best < -9e3) { win = nearIdx; wt = nt; }
    Prim wPrim = pr[win];
    int winPart = int(wPrim.info.x);

    float3 vF = u.headF.xyz, vL = u.headL.xyz, vU = u.headU.xyz;
    float2 hq = (p - u.headC.xy) / u.headC.w;
    float hh = 1.0 - dot(hq, hq);
    float3 hv = float3(hq, sqrt(max(hh, 0.0)));
    float f = dot(hv, vF), l = dot(hv, vL), uu = dot(hv, vU);

    // Pass 2: Softmax Z-blended fur mask & normal across ALL overlapping fur primitives!
    // Eliminates hard 1px stair-stepped Z-intersection seams completely.
    float accMask = 0.0, accEar = 0.0, accHead = 0.0, accMuzzle = 0.0, accW = 0.0;
    float3 accNrm = float3(0.0, 0.0, 0.0);
    float earSide = 1.0;

    [loop] for (int j = 0; j < n; j++) {
        Prim q = pr[j];
        int part = int(q.info.x);
        if (part >= 10 && part != 12) continue;
        float d = cone(p, q.a.xy, q.b.xy, q.a.w, q.b.w);
        if (d > 2.2) continue;
        float2 ba = q.b.xy - q.a.xy;
        float t = clamp(dot(p - q.a.xy, ba) / max(dot(ba, ba), 1e-3), 0.0, 1.0);
        float r = lerp(q.a.w, q.b.w, t), z = lerp(q.a.z, q.b.z, t);
        float2 off = p - lerp(q.a.xy, q.b.xy, t);
        float h = sqrt(max(r * r - dot(off, off), 0.0));
        float zz = z + h;
        // Soft exponential weight across ~4.5 world units of height overlap + SDF skirt
        float w = exp((zz - best) * 0.34) * smoothstep(2.2, -0.4, d);
        float3 nrmJ = float3(off, h) / max(r, 1e-3);
        float T = lerp(q.info.y, q.info.z, t);
        float dorsal = dot(nrmJ, q.up.xyz);

        accMask += w * coatMask(part, T, dorsal, f, l, uu, hh);
        if (part == 8) {
            accEar += w * smoothstep(0.08, 0.42, T);
            earSide = q.info.w;
        }
        if (part == 2) accHead += w;
        if (part == 12) accMuzzle += w;
        accNrm += w * nrmJ;
        accW += w;
    }

    float normW = max(accW, 1e-4);
    float m = accMask / normW;
    float headW = accHead / normW;
    float earW = accEar / normW;
    float3 rawNrm = accNrm / normW;
    float nLen2 = dot(rawNrm, rawNrm);
    float3 nrm = (nLen2 > 1e-6) ? (rawNrm * rsqrt(nLen2)) : float3(0, 0, 1);

    float3 col = lerp(u.fur.rgb, u.fur2.rgb, clamp(m, 0.0, 1.0));

    // Smooth 360-degree mid-torso plush tee (zero blotches in dizzy roll, zero sharp vertical cut under cheek!)
    if (u.p3.w > 0.5 && winPart != 8 && winPart != 9 && winPart != 12 && winPart != 7) {
        Prim torso = pr[0];
        float2 tb = torso.b.xy - torso.a.xy;
        float tLen2 = max(dot(tb, tb), 1e-3);
        float tTorso = dot(p - torso.a.xy, tb) / tLen2;
        float dTorso = cone(p, torso.a.xy, torso.b.xy, torso.a.w + 1.5, torso.b.w + 1.5);
        float shirtSpan = smoothstep(-0.08, 0.08, tTorso) * smoothstep(1.02, 0.80, tTorso);
        float clearHead = smoothstep(0.55, 0.12, headW);
        float shirtMask = shirtSpan * smoothstep(3.5, -2.5, dTorso) * clearHead * (1.0 - earW);
        float3 teeCol = u.acc.rgb * lerp(0.88, 1.08, clamp(nrm.y * 0.5 + 0.5, 0.0, 1.0));
        col = lerp(col, teeCol, clamp(shirtMask, 0.0, 1.0));
    }

    // Soft pale-gray plush inner ear
    if (earW > 0.05) {
        float d = earSide > 0 ? dEar : dEar2;
        col = lerp(col, u.inner.rgb, earW * cover(d + 2.3, aa * 2.0) * smoothstep(0.05, 0.32, vF.z));
    }

    // Subtle soft underside ambient occlusion for rounded plush volume
    float lightGrad = lerp(0.92, 1.03, smoothstep(-2.4, 0.8, nrm.y));
    col *= lightGrad * lerp(float3(.93, .92, .91), (float3)(1), smoothstep(-3.0, -.5, (p.y - u.headC.y) / u.headC.w));

    // Half-lidded grumpy Husky eyes (smoothly faded off the muzzle edge so they NEVER clip sharply!)
    float eyeZone = smoothstep(0.18, 0.52, headW + accMuzzle / normW * 0.15);
    if (eyeZone > 0.01 && hh > 0.0 && f > 0.0) {
        float es = .245 * u.p2.w, ex = .43;
        float2 e = float2(abs(l) - ex, uu - .03) / es;
        float fw = max(aa / u.headC.w / es * 1.1 / max(.3, abs(f)), .02);
        float3 eyeCol = (u.fx.z > 0.5 && l >= 0.0) ? float3(0.90, 0.63, 0.22) : u.eye.rgb;
        if (abs(l) < 1.0) {
            int mode = int(u.p1.z);
            float open = u.p1.w;
            if (mode == 0 && open < .25) mode = 2;
            float3 ecTarget = col;
            if (mode == 0) {
                float2 eg = float2(e.x, e.y / lerp(.35, 1.0, open));
                float dEye = length(float2(eg.x * 0.85, eg.y * 1.15)) - 1.02;
                float slant = eg.y - (0.14 + e.x * 0.44);
                float dShape = max(dEye, slant);
                float dRim = abs(dShape) - 0.10;
                ecTarget = lerp(ecTarget, float3(0.98, 0.99, 1.00), cover(dShape, fw));
                float2 ic = eg - float2(-0.08, -0.02);
                float rIris = length(ic);
                ecTarget = lerp(ecTarget, eyeCol, cover(max(dShape, rIris - 0.62), fw));
                ecTarget = lerp(ecTarget, u.pupil.rgb, cover(max(dShape, rIris - 0.34), fw));
                ecTarget = lerp(ecTarget, float3(1.0, 1.0, 1.0), cover(max(dShape, length(ic - float2(-0.18, 0.16)) - 0.14), fw));
                ecTarget = lerp(ecTarget, u.pupil.rgb, cover(dRim, fw));
            } else if (mode == 3) {
                float r = length(e);
                float a = atan2(e.y, e.x) / 6.28318 * (l > 0 ? 1 : -1);
                float sp = abs(frac(r * 2.3 - a - u.view.w * 2.2) - .5) * 2;
                ecTarget = lerp(ecTarget, float3(1.0, 0.97, 0.88), cover(r - 1.12, fw));
                ecTarget = lerp(ecTarget, float3(0.12, 0.14, 0.18), cover(r - 1.06, fw) * smoothstep(.32, .56, sp));
            } else {
                float sg = mode == 1 ? 1 : -1;
                float2 g = float2(e.x, ((e.y + 0.08) * sg + .38));
                float arc = max(abs(length(g) - 0.90) - .23, -(g.y - .18));
                ecTarget = lerp(ecTarget, float3(0.08, 0.11, 0.16), cover(arc, fw));
            }
            col = lerp(col, ecTarget, eyeZone * smoothstep(0.02, 0.18, f));
        }
    }

    // Round button black nose + orthonormal screen-aligned grumpy inverted-T mouth
    bool onFace = (headW + accMuzzle / normW) > 0.35;
    if (onFace && vF.z > -0.25) {
        float2 c = u.headC.xy + (vF.xy * 1.02 - vU.xy * 0.24) * u.headC.w;
        float2 g = (p - c) / u.headC.w;
        float w2 = 0.20 * max(0.62, abs(vF.z));
        float h2 = 0.15;
        col = lerp(col, float3(0.08, 0.08, 0.10), cover((length(g / float2(w2, h2)) - 1.0) * h2, aa / u.headC.w));
        if (vF.z > 0.12) {
            float mouthOpen = clamp(u.p2.x, 0.0, 1.0);
            if (mouthOpen > 0.18) {
                float2 mg = g - float2(0.0, -0.34);
                float mr = 0.075 + 0.085 * mouthOpen;
                float dOpen = (length(mg / float2(mr * 0.9, mr * 1.15)) - 1.0) * mr;
                col = lerp(col, float3(0.14, 0.08, 0.10), cover(dOpen, aa / u.headC.w));
                float dTongue = (length((mg - float2(0.0, -mr * 0.35)) / float2(mr * 0.58, mr * 0.45)) - 1.0) * mr;
                col = lerp(col, float3(0.92, 0.46, 0.54), cover(dTongue, aa / u.headC.w) * smoothstep(0.28, 0.65, mouthOpen));
            } else {
                float philtrum = sdSegment(g, float2(0.0, -0.14), float2(0.0, -0.32)) - 0.022;
                float mw = 0.16 * max(0.35, abs(vF.z));
                float frownL = sdSegment(g, float2(0.0, -0.32), float2(-mw, -0.40)) - 0.022;
                float frownR = sdSegment(g, float2(0.0, -0.32), float2(mw, -0.40)) - 0.022;
                float dMouth = min(philtrum, min(frownL, frownR));
                col = lerp(col, float3(0.09, 0.10, 0.13), cover(dMouth, aa / u.headC.w));
            }
        }
    }

    float inside = cover(D, aa), ow = u.p1.y, rim = cover(D - ow, aa);
    float heightAtten = clamp(1.0 - max(u.headC.y - 84.0, 0.0) * 0.008, 0.48, 1.0);
    float shadow = u.p3.x * heightAtten * (.85 * smoothstep(9.0, -12.0, S) + .75 * smoothstep(8.0, -5.0, contact));
    float4 c = float4(0, 0, 0, shadow);
    c = c * (1 - rim) + float4(u.outline.rgb, 1) * rim;
    c = c * (1 - inside) + float4(col, 1) * inside;

    // --- Diegetic floating state FX (zero extra OS windows!) ---
    int fxKind = int(u.fx.x + 0.5);
    float ft = u.fx.y;
    float2 anchor = float2(u.headC.x, max(u.headC.y + u.headC.w * 1.45, 112.0));
    if (fxKind == 1) {
        float p1 = frac(ft * 0.45);
        float p2 = frac(ft * 0.45 + 0.5);
        float2 c1 = anchor + float2(18.0 + sin(p1 * 6.28) * 5.0, p1 * 48.0);
        float2 c2 = anchor + float2(28.0 + sin(p2 * 6.28 + 1.5) * 4.0, p2 * 44.0 + 4.0);
        float dz1 = sdZ(p - c1, 9.0 + p1 * 4.0);
        float dz2 = sdZ(p - c2, 6.5 + p2 * 3.0);
        float a1 = sin(p1 * 3.14159), a2 = sin(p2 * 3.14159);
        c = over(c, float3(0.14, 0.22, 0.34), cover(dz1 - 1.8, aa) * a1 * 0.9);
        c = over(c, float3(0.55, 0.78, 1.00), cover(dz1, aa) * a1);
        c = over(c, float3(0.14, 0.22, 0.34), cover(dz2 - 1.5, aa) * a2 * 0.9);
        c = over(c, float3(0.75, 0.89, 1.00), cover(dz2, aa) * a2);
    } else if (fxKind == 2) {
        // Orbiting golden stars mathematically guaranteed ABOVE the highest paw/ear/head point!
        float2 sc = float2(120.0, max(u.headC.y + u.headC.w * 1.45, maxBodyY + 20.0));
        [unroll] for (int k = 0; k < 3; k++) {
            float ang = ft * 4.2 + k * 2.09439;
            float2 sp = sc + float2(cos(ang) * 34.0, sin(ang) * 8.0);
            float dStar = sdStar4(p - sp, 8.0 + sin(ang) * 1.5);
            c = over(c, float3(0.24, 0.16, 0.05), cover(dStar - 1.8, aa));
            c = over(c, float3(1.00, 0.84, 0.20), cover(dStar, aa));
        }
    } else if (fxKind == 3) {
        float p1 = frac(ft * 0.75);
        float p2 = frac(ft * 0.75 + 0.5);
        float2 h1 = anchor + float2(-14.0 + sin(p1 * 6.28) * 6.0, p1 * 44.0);
        float2 h2 = anchor + float2(14.0 + sin(p2 * 6.28 + 1.0) * 6.0, p2 * 40.0 + 6.0);
        float dh1 = sdHeart(p - h1, 10.0);
        float dh2 = sdHeart(p - h2, 8.0);
        float a1 = sin(p1 * 3.14159), a2 = sin(p2 * 3.14159);
        c = over(c, float3(0.32, 0.08, 0.14), cover(dh1 - 1.6, aa) * a1 * 0.9);
        c = over(c, float3(0.96, 0.34, 0.48), cover(dh1, aa) * a1);
        c = over(c, float3(0.32, 0.08, 0.14), cover(dh2 - 1.4, aa) * a2 * 0.9);
        c = over(c, float3(1.00, 0.52, 0.62), cover(dh2, aa) * a2);
    } else if (fxKind == 4) {
        float prog = clamp(ft / 0.38, 0.0, 1.0);
        float2 rc = float2(120.0, 56.0);
        float ringR = 14.0 + prog * 34.0;
        float dr = abs(length((p - rc) * float2(1.0, 1.8)) - ringR) - 2.4 * (1.0 - prog);
        c = over(c, float3(0.30, 0.78, 1.00), cover(dr, aa) * (1.0 - prog) * 0.85);
    } else if (fxKind == 5) {
        // Rising ice-blue sound wave arcs for Howl ("Awooo!")
        float2 wc = anchor + float2(16.0, 8.0);
        [unroll] for (int k = 0; k < 2; k++) {
            float prog = frac(ft * 1.15 + k * 0.5);
            float radW = 10.0 + prog * 28.0;
            float2 dp = p - wc;
            float ang = atan2(dp.y, dp.x);
            float arcMask = step(0.15, ang) * step(ang, 1.55);
            float dw = abs(length(dp) - radW) - 1.8;
            float alpha = sin(prog * 3.14159) * arcMask * 0.9;
            c = over(c, float3(0.30, 0.76, 1.00), cover(dw, aa) * alpha);
        }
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
