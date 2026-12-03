#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
APP_NAME="Hue Studio"
BUNDLE_ID="com.alek.hue-gpui"
INSTALL_DIR="${1:-/Applications}"
APP_BUNDLE="${INSTALL_DIR}/${APP_NAME}.app"
BINARY_SRC="${ROOT_DIR}/target/release/hue-gpui"

if [[ ! -x "${BINARY_SRC}" ]]; then
  echo "Building release binary..."
  cargo build --release --manifest-path "${ROOT_DIR}/Cargo.toml"
fi

TMP_DIR="$(mktemp -d)"
trap 'rm -rf "${TMP_DIR}"' EXIT

ICONSET_DIR="${TMP_DIR}/AppIcon.iconset"
mkdir -p "${ICONSET_DIR}"

# Render a crisp 1024x1024 luminous obsidian + Hue gradient icon using pure Python (zlib + struct)
python3 - "${TMP_DIR}/icon_1024.png" <<'PY'
import math, struct, sys, zlib

out_path = sys.argv[1]
W = H = 1024
cx = cy = W / 2.0

def clamp(v, lo=0.0, hi=1.0):
    return lo if v < lo else (hi if v > hi else v)

def smoothstep(e0, e1, x):
    t = clamp((x - e0) / (e1 - e0))
    return t * t * (3.0 - 2.0 * t)

def lerp(a, b, t):
    return a + (b - a) * t

# Superellipse mask (macOS squircle)
half = W * 0.445
rows = bytearray()
for y in range(H):
    rows.append(0)  # PNG filter type 0
    ny = (y - cy) / half
    ay = abs(ny)
    for x in range(W):
        nx = (x - cx) / half
        ax = abs(nx)
        # Superellipse exponent ~4.6 matches macOS icon curvature closely
        d_sq = (ax ** 4.6 + ay ** 4.6) ** (1.0 / 4.6)
        alpha = 1.0 - smoothstep(0.985, 1.005, d_sq)
        if alpha <= 0.001:
            rows.extend((0, 0, 0, 0))
            continue

        # Base deep obsidian gradient
        bg_t = clamp((y / H) * 0.85 + (x / W) * 0.15)
        r = lerp(24.0, 10.0, bg_t)
        g = lerp(24.0, 10.0, bg_t)
        b = lerp(30.0, 14.0, bg_t)

        # Soft ambient luminous bloom behind bulb
        dx = (x - cx) / W
        dy = (y - (cy - 36.0)) / H
        dist = math.hypot(dx, dy)
        glow = math.exp(-dist * dist * 13.5)
        # Warm amber-gold top-left to magenta-rose bottom-right
        hue_t = clamp((dx + dy + 0.45) / 0.9)
        gr = lerp(251.0, 236.0, hue_t)
        gg = lerp(191.0, 72.0, hue_t)
        gb = lerp(36.0, 153.0, hue_t)

        r += gr * glow * 0.42
        g += gg * glow * 0.42
        b += gb * glow * 0.42

        # Glowing central bulb orb
        orb_r = 0.205
        orb_mask = 1.0 - smoothstep(orb_r - 0.006, orb_r + 0.006, dist)
        if orb_mask > 0.0:
            # Bright luminous core with top-left specular highlight
            hl_dist = math.hypot(dx + 0.055, dy + 0.06)
            hl = math.exp(-hl_dist * hl_dist * 45.0)
            or_r = lerp(255.0, 244.0, hue_t) + 40.0 * hl
            or_g = lerp(218.0, 114.0, hue_t) + 55.0 * hl
            or_b = lerp(102.0, 182.0, hue_t) + 70.0 * hl
            r = lerp(r, or_r, orb_mask)
            g = lerp(g, or_g, orb_mask)
            b = lerp(b, or_b, orb_mask)

        # Sleek metallic bulb base below orb
        bx = abs(x - cx) / W
        by = (y - (cy + 195.0)) / H
        if bx < 0.095 and abs(by) < 0.048:
            # Rounded cap ribs
            cap_d = max(bx / 0.095, abs(by) / 0.048)
            cap_m = 1.0 - smoothstep(0.86, 1.0, cap_d)
            rib = 0.85 + 0.15 * math.cos(by * 170.0)
            r = lerp(r, 185.0 * rib, cap_m)
            g = lerp(g, 185.0 * rib, cap_m)
            b = lerp(b, 198.0 * rib, cap_m)

        # Subtle specular inner rim on squircle
        rim = smoothstep(0.935, 0.975, d_sq) * (1.0 - smoothstep(0.975, 0.995, d_sq))
        r += 48.0 * rim
        g += 48.0 * rim
        b += 56.0 * rim

        rows.append(int(clamp(r, 0.0, 255.0)))
        rows.append(int(clamp(g, 0.0, 255.0)))
        rows.append(int(clamp(b, 0.0, 255.0)))
        rows.append(int(clamp(alpha * 255.0, 0.0, 255.0)))

def png_chunk(kind, data):
    return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data) & 0xFFFFFFFF)

ihdr = struct.pack(">IIBBBBB", W, H, 8, 6, 0, 0, 0)
idat = zlib.compress(bytes(rows), 6)
with open(out_path, "wb") as f:
    f.write(b"\x89PNG\r\n\x1a\n")
    f.write(png_chunk(b"IHDR", ihdr))
    f.write(png_chunk(b"IDAT", idat))
    f.write(png_chunk(b"IEND", b""))
PY

for sz in 16 32 128 256 512; do
  sips -z "${sz}" "${sz}" "${TMP_DIR}/icon_1024.png" --out "${ICONSET_DIR}/icon_${sz}x${sz}.png" >/dev/null
  dbl=$((sz * 2))
  sips -z "${dbl}" "${dbl}" "${TMP_DIR}/icon_1024.png" --out "${ICONSET_DIR}/icon_${sz}x${sz}@2x.png" >/dev/null
done

iconutil -c icns "${ICONSET_DIR}" -o "${TMP_DIR}/AppIcon.icns"

rm -rf "${APP_BUNDLE}"
mkdir -p "${APP_BUNDLE}/Contents/MacOS" "${APP_BUNDLE}/Contents/Resources"

cp "${BINARY_SRC}" "${APP_BUNDLE}/Contents/MacOS/hue-gpui"
chmod +x "${APP_BUNDLE}/Contents/MacOS/hue-gpui"
cp "${TMP_DIR}/AppIcon.icns" "${APP_BUNDLE}/Contents/Resources/AppIcon.icns"

cat > "${APP_BUNDLE}/Contents/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleDevelopmentRegion</key>
    <string>en</string>
    <key>CFBundleDisplayName</key>
    <string>${APP_NAME}</string>
    <key>CFBundleExecutable</key>
    <string>hue-gpui</string>
    <key>CFBundleIconFile</key>
    <string>AppIcon</string>
    <key>CFBundleIdentifier</key>
    <string>${BUNDLE_ID}</string>
    <key>CFBundleInfoDictionaryVersion</key>
    <string>6.0</string>
    <key>CFBundleName</key>
    <string>${APP_NAME}</string>
    <key>CFBundlePackageType</key>
    <string>APPL</string>
    <key>CFBundleShortVersionString</key>
    <string>0.1.0</string>
    <key>CFBundleVersion</key>
    <string>1</string>
    <key>LSMinimumSystemVersion</key>
    <string>13.0</string>
    <key>LSUIElement</key>
    <true/>
    <key>NSHighResolutionCapable</key>
    <true/>
    <key>NSLocalNetworkUsageDescription</key>
    <string>Hue Studio connects to your local Philips Hue Bridge over HTTPS to control your lights.</string>
</dict>
</plist>
EOF

codesign --force --deep --sign - "${APP_BUNDLE}"
echo "Installed ${APP_BUNDLE}"
