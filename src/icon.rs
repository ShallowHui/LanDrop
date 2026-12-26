//! 球形金色魔晶石品牌图标：纯代码测地线多切面超采样光栅化与内嵌 SVG。
//!
//! 几何切面、色阶渐变与星芒高光严格对齐已验证交互原型中的 `36×36` 坐标系，
//! 供运行期系统托盘挂载、桌面小窗标题图标及打包期 `.png` / `.ico` / `.icns` 导出复用。

use std::sync::OnceLock;

/// 供桌面 UI（Iced SVG 控件）直接渲染的球形金色魔晶石品牌 SVG。
pub const LOGO_SVG: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 36 36">
  <defs>
    <clipPath id="mc-sphere-clip"><circle cx="18" cy="18" r="14.4"/></clipPath>
    <linearGradient id="mc-f-brightest" x1="0%" y1="0%" x2="100%" y2="100%">
      <stop offset="0%" stop-color="#FFFFFF"/>
      <stop offset="45%" stop-color="#FEF9C3"/>
      <stop offset="100%" stop-color="#FDE047"/>
    </linearGradient>
    <linearGradient id="mc-f-light" x1="0%" y1="0%" x2="100%" y2="100%">
      <stop offset="0%" stop-color="#FEF08A"/>
      <stop offset="100%" stop-color="#FACC15"/>
    </linearGradient>
    <linearGradient id="mc-f-warm" x1="0%" y1="0%" x2="100%" y2="100%">
      <stop offset="0%" stop-color="#FDE047"/>
      <stop offset="100%" stop-color="#F59E0B"/>
    </linearGradient>
    <linearGradient id="mc-f-mid" x1="0%" y1="0%" x2="100%" y2="100%">
      <stop offset="0%" stop-color="#FBBF24"/>
      <stop offset="100%" stop-color="#D97706"/>
    </linearGradient>
    <linearGradient id="mc-f-deep" x1="0%" y1="0%" x2="100%" y2="100%">
      <stop offset="0%" stop-color="#F59E0B"/>
      <stop offset="100%" stop-color="#B45309"/>
    </linearGradient>
    <linearGradient id="mc-f-shadow" x1="0%" y1="0%" x2="100%" y2="100%">
      <stop offset="0%" stop-color="#D97706"/>
      <stop offset="100%" stop-color="#78350F"/>
    </linearGradient>
    <radialGradient id="mc-mana-core" cx="38%" cy="35%" r="70%">
      <stop offset="0%" stop-color="#FFFFFF"/>
      <stop offset="30%" stop-color="#FEF9C3"/>
      <stop offset="72%" stop-color="#FBBF24"/>
      <stop offset="100%" stop-color="#EA580C"/>
    </radialGradient>
    <radialGradient id="mc-sphere-shade" cx="32%" cy="28%" r="74%">
      <stop offset="0%" stop-color="#FFFFFF" stop-opacity="0.32"/>
      <stop offset="52%" stop-color="#F59E0B" stop-opacity="0"/>
      <stop offset="84%" stop-color="#92400E" stop-opacity="0.22"/>
      <stop offset="100%" stop-color="#451A03" stop-opacity="0.42"/>
    </radialGradient>
    <linearGradient id="mc-rim-grad" x1="12%" y1="10%" x2="88%" y2="90%">
      <stop offset="0%" stop-color="#FDE047"/>
      <stop offset="45%" stop-color="#D97706"/>
      <stop offset="100%" stop-color="#78350F"/>
    </linearGradient>
  </defs>
  <circle cx="18" cy="18.6" r="14.6" fill="#F59E0B" fill-opacity="0.18"/>
  <g clip-path="url(#mc-sphere-clip)">
    <circle cx="18" cy="18" r="14.6" fill="#D97706"/>
    <polygon points="17.4,10.5 18.0,2.4 11.8,7.4" fill="url(#mc-f-brightest)"/>
    <polygon points="17.4,10.5 24.2,7.4 18.0,2.4" fill="url(#mc-f-light)"/>
    <polygon points="11.4,13.7 11.8,7.4 4.2,10.2" fill="url(#mc-f-brightest)"/>
    <polygon points="11.4,13.7 4.2,10.2 5.8,18.0" fill="url(#mc-f-light)"/>
    <polygon points="23.3,13.7 31.8,10.2 24.2,7.4" fill="url(#mc-f-warm)"/>
    <polygon points="23.3,13.7 30.2,18.0 31.8,10.2" fill="url(#mc-f-mid)"/>
    <polygon points="11.6,20.8 5.8,18.0 4.2,25.8" fill="url(#mc-f-warm)"/>
    <polygon points="11.6,20.8 4.2,25.8 11.8,28.6" fill="url(#mc-f-mid)"/>
    <polygon points="23.5,20.8 31.8,25.8 30.2,18.0" fill="url(#mc-f-deep)"/>
    <polygon points="23.5,20.8 24.2,28.6 31.8,25.8" fill="url(#mc-f-shadow)"/>
    <polygon points="17.6,24.1 11.8,28.6 18.0,33.6" fill="url(#mc-f-deep)"/>
    <polygon points="17.6,24.1 18.0,33.6 24.2,28.6" fill="url(#mc-f-shadow)"/>
    <polygon points="18.0,2.4 4.2,10.2 11.8,7.4" fill="url(#mc-f-brightest)"/>
    <polygon points="18.0,2.4 24.2,7.4 31.8,10.2" fill="url(#mc-f-warm)"/>
    <polygon points="4.2,10.2 4.2,25.8 5.8,18.0" fill="url(#mc-f-light)"/>
    <polygon points="31.8,10.2 30.2,18.0 31.8,25.8" fill="url(#mc-f-deep)"/>
    <polygon points="4.2,25.8 18.0,33.6 11.8,28.6" fill="url(#mc-f-deep)"/>
    <polygon points="31.8,25.8 24.2,28.6 18.0,33.6" fill="url(#mc-f-shadow)"/>
    <polygon points="11.4,13.7 17.4,10.5 11.8,7.4" fill="url(#mc-f-brightest)"/>
    <polygon points="17.4,10.5 23.3,13.7 24.2,7.4" fill="url(#mc-f-light)"/>
    <polygon points="11.6,20.8 11.4,13.7 5.8,18.0" fill="url(#mc-f-light)"/>
    <polygon points="23.3,13.7 23.5,20.8 30.2,18.0" fill="url(#mc-f-mid)"/>
    <polygon points="17.6,24.1 11.6,20.8 11.8,28.6" fill="url(#mc-f-mid)"/>
    <polygon points="23.5,20.8 17.6,24.1 24.2,28.6" fill="url(#mc-f-deep)"/>
    <polygon points="17.4,10.5 23.3,13.7 23.5,20.8 17.6,24.1 11.6,20.8 11.4,13.7" fill="url(#mc-mana-core)"/>
    <g fill="none" stroke="#FFFFFF" stroke-opacity="0.68" stroke-width="0.65" stroke-linejoin="round">
      <polygon points="17.4,10.5 23.3,13.7 23.5,20.8 17.6,24.1 11.6,20.8 11.4,13.7"/>
      <polyline points="11.8,7.4 17.4,10.5 24.2,7.4"/>
      <polyline points="11.8,7.4 11.4,13.7 5.8,18.0 11.6,20.8 11.8,28.6"/>
      <polyline points="24.2,7.4 23.3,13.7 30.2,18.0 23.5,20.8 24.2,28.6"/>
      <polyline points="11.8,28.6 17.6,24.1 24.2,28.6"/>
      <line x1="17.4" y1="10.5" x2="18.0" y2="2.4"/>
      <line x1="17.6" y1="24.1" x2="18.0" y2="33.6"/>
      <line x1="11.4" y1="13.7" x2="4.2" y2="10.2"/>
      <line x1="23.3" y1="13.7" x2="31.8" y2="10.2"/>
      <line x1="11.6" y1="20.8" x2="4.2" y2="25.8"/>
      <line x1="23.5" y1="20.8" x2="31.8" y2="25.8"/>
    </g>
    <circle cx="18" cy="18" r="14.5" fill="url(#mc-sphere-shade)"/>
  </g>
  <circle cx="18" cy="18" r="14.1" fill="none" stroke="url(#mc-rim-grad)" stroke-width="1.05"/>
  <circle cx="18" cy="18" r="13.2" fill="none" stroke="#FFFFFF" stroke-opacity="0.32" stroke-width="0.55"/>
  <path d="M12.2 8.4 L12.9 10.4 L14.9 11.1 L12.9 11.8 L12.2 13.8 L11.5 11.8 L9.5 11.1 L11.5 10.4 Z" fill="#FFFFFF"/>
</svg>"##;

#[derive(Clone, Copy)]
struct Pt {
    x: f32,
    y: f32,
}

impl Pt {
    const fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }
}

#[derive(Clone, Copy)]
struct Rgba {
    r: f32,
    g: f32,
    b: f32,
    a: f32,
}

impl Rgba {
    const fn from_hex(hex: u32, a: f32) -> Self {
        Self {
            r: ((hex >> 16) & 0xFF) as f32 / 255.0,
            g: ((hex >> 8) & 0xFF) as f32 / 255.0,
            b: (hex & 0xFF) as f32 / 255.0,
            a,
        }
    }

    /// Porter-Duff Source-Over 混合（直通 Alpha）。
    fn over(self, dst: Rgba) -> Rgba {
        let out_a = self.a + dst.a * (1.0 - self.a);
        if out_a <= 1e-6 {
            return Rgba {
                r: 0.0,
                g: 0.0,
                b: 0.0,
                a: 0.0,
            };
        }
        let inv = 1.0 - self.a;
        Rgba {
            r: (self.r * self.a + dst.r * dst.a * inv) / out_a,
            g: (self.g * self.a + dst.g * dst.a * inv) / out_a,
            b: (self.b * self.a + dst.b * dst.a * inv) / out_a,
            a: out_a,
        }
    }
}

fn lerp_rgba(c0: Rgba, c1: Rgba, t: f32) -> Rgba {
    let t = t.clamp(0.0, 1.0);
    Rgba {
        r: c0.r + (c1.r - c0.r) * t,
        g: c0.g + (c1.g - c0.g) * t,
        b: c0.b + (c1.b - c0.b) * t,
        a: c0.a + (c1.a - c0.a) * t,
    }
}

fn sample_stops(stops: &[(f32, Rgba)], t: f32) -> Rgba {
    let t = t.clamp(0.0, 1.0);
    if t <= stops[0].0 {
        return stops[0].1;
    }
    for pair in stops.windows(2) {
        let (t0, c0) = pair[0];
        let (t1, c1) = pair[1];
        if t <= t1 {
            let local = if (t1 - t0).abs() < 1e-6 {
                0.0
            } else {
                (t - t0) / (t1 - t0)
            };
            return lerp_rgba(c0, c1, local);
        }
    }
    stops[stops.len() - 1].1
}

#[derive(Clone, Copy)]
enum FacetTone {
    Brightest,
    Light,
    Warm,
    Mid,
    Deep,
    Shadow,
}

impl FacetTone {
    fn sample(self, t: f32) -> Rgba {
        match self {
            FacetTone::Brightest => sample_stops(
                &[
                    (0.0, Rgba::from_hex(0xFFFFFF, 1.0)),
                    (0.45, Rgba::from_hex(0xFEF9C3, 1.0)),
                    (1.0, Rgba::from_hex(0xFDE047, 1.0)),
                ],
                t,
            ),
            FacetTone::Light => lerp_rgba(
                Rgba::from_hex(0xFEF08A, 1.0),
                Rgba::from_hex(0xFACC15, 1.0),
                t,
            ),
            FacetTone::Warm => lerp_rgba(
                Rgba::from_hex(0xFDE047, 1.0),
                Rgba::from_hex(0xF59E0B, 1.0),
                t,
            ),
            FacetTone::Mid => lerp_rgba(
                Rgba::from_hex(0xFBBF24, 1.0),
                Rgba::from_hex(0xD97706, 1.0),
                t,
            ),
            FacetTone::Deep => lerp_rgba(
                Rgba::from_hex(0xF59E0B, 1.0),
                Rgba::from_hex(0xB45309, 1.0),
                t,
            ),
            FacetTone::Shadow => lerp_rgba(
                Rgba::from_hex(0xD97706, 1.0),
                Rgba::from_hex(0x78350F, 1.0),
                t,
            ),
        }
    }
}

#[derive(Clone, Copy)]
struct TriFacet {
    a: Pt,
    b: Pt,
    c: Pt,
    tone: FacetTone,
    min_x: f32,
    max_x: f32,
    min_y: f32,
    max_y: f32,
}

impl TriFacet {
    const fn new(a: Pt, b: Pt, c: Pt, tone: FacetTone) -> Self {
        let min_x = min3(a.x, b.x, c.x);
        let max_x = max3(a.x, b.x, c.x);
        let min_y = min3(a.y, b.y, c.y);
        let max_y = max3(a.y, b.y, c.y);
        Self {
            a,
            b,
            c,
            tone,
            min_x,
            max_x,
            min_y,
            max_y,
        }
    }

    fn contains(&self, p: Pt) -> bool {
        if p.x < self.min_x || p.x > self.max_x || p.y < self.min_y || p.y > self.max_y {
            return false;
        }
        point_in_triangle(p, self.a, self.b, self.c)
    }

    /// 模拟 SVG `objectBoundingBox` 从 `(0%, 0%)` 到 `(100%, 100%)` 的对角线线性渐变。
    fn color_at(&self, p: Pt) -> Rgba {
        let w = (self.max_x - self.min_x).max(1e-4);
        let h = (self.max_y - self.min_y).max(1e-4);
        let u = (p.x - self.min_x) / w;
        let v = (p.y - self.min_y) / h;
        let t = 0.5 * (u + v);
        self.tone.sample(t)
    }
}

const fn min3(a: f32, b: f32, c: f32) -> f32 {
    let m = if a < b { a } else { b };
    if m < c { m } else { c }
}

const fn max3(a: f32, b: f32, c: f32) -> f32 {
    let m = if a > b { a } else { b };
    if m > c { m } else { c }
}

fn edge_cross(a: Pt, b: Pt, p: Pt) -> f32 {
    (b.x - a.x) * (p.y - a.y) - (b.y - a.y) * (p.x - a.x)
}

fn point_in_triangle(p: Pt, a: Pt, b: Pt, c: Pt) -> bool {
    let d1 = edge_cross(a, b, p);
    let d2 = edge_cross(b, c, p);
    let d3 = edge_cross(c, a, p);
    let has_neg = (d1 < 0.0) || (d2 < 0.0) || (d3 < 0.0);
    let has_pos = (d1 > 0.0) || (d2 > 0.0) || (d3 > 0.0);
    !(has_neg && has_pos)
}

fn point_in_polygon(p: Pt, poly: &[Pt]) -> bool {
    let mut inside = false;
    let mut j = poly.len() - 1;
    for i in 0..poly.len() {
        let pi = poly[i];
        let pj = poly[j];
        let intersects = ((pi.y > p.y) != (pj.y > p.y))
            && (p.x < (pj.x - pi.x) * (p.y - pi.y) / (pj.y - pi.y + 1e-12) + pi.x);
        if intersects {
            inside = !inside;
        }
        j = i;
    }
    inside
}

fn dist_sq_to_segment(p: Pt, a: Pt, b: Pt) -> f32 {
    let abx = b.x - a.x;
    let aby = b.y - a.y;
    let len_sq = abx * abx + aby * aby;
    if len_sq < 1e-8 {
        let dx = p.x - a.x;
        let dy = p.y - a.y;
        return dx * dx + dy * dy;
    }
    let t = (((p.x - a.x) * abx + (p.y - a.y) * aby) / len_sq).clamp(0.0, 1.0);
    let proj_x = a.x + t * abx;
    let proj_y = a.y + t * aby;
    let dx = p.x - proj_x;
    let dy = p.y - proj_y;
    dx * dx + dy * dy
}

const FACETS: [TriFacet; 24] = [
    // 外圈 12 个测地线球面宝石切面
    TriFacet::new(
        Pt::new(17.4, 10.5),
        Pt::new(18.0, 2.4),
        Pt::new(11.8, 7.4),
        FacetTone::Brightest,
    ),
    TriFacet::new(
        Pt::new(17.4, 10.5),
        Pt::new(24.2, 7.4),
        Pt::new(18.0, 2.4),
        FacetTone::Light,
    ),
    TriFacet::new(
        Pt::new(11.4, 13.7),
        Pt::new(11.8, 7.4),
        Pt::new(4.2, 10.2),
        FacetTone::Brightest,
    ),
    TriFacet::new(
        Pt::new(11.4, 13.7),
        Pt::new(4.2, 10.2),
        Pt::new(5.8, 18.0),
        FacetTone::Light,
    ),
    TriFacet::new(
        Pt::new(23.3, 13.7),
        Pt::new(31.8, 10.2),
        Pt::new(24.2, 7.4),
        FacetTone::Warm,
    ),
    TriFacet::new(
        Pt::new(23.3, 13.7),
        Pt::new(30.2, 18.0),
        Pt::new(31.8, 10.2),
        FacetTone::Mid,
    ),
    TriFacet::new(
        Pt::new(11.6, 20.8),
        Pt::new(5.8, 18.0),
        Pt::new(4.2, 25.8),
        FacetTone::Warm,
    ),
    TriFacet::new(
        Pt::new(11.6, 20.8),
        Pt::new(4.2, 25.8),
        Pt::new(11.8, 28.6),
        FacetTone::Mid,
    ),
    TriFacet::new(
        Pt::new(23.5, 20.8),
        Pt::new(31.8, 25.8),
        Pt::new(30.2, 18.0),
        FacetTone::Deep,
    ),
    TriFacet::new(
        Pt::new(23.5, 20.8),
        Pt::new(24.2, 28.6),
        Pt::new(31.8, 25.8),
        FacetTone::Shadow,
    ),
    TriFacet::new(
        Pt::new(17.6, 24.1),
        Pt::new(11.8, 28.6),
        Pt::new(18.0, 33.6),
        FacetTone::Deep,
    ),
    TriFacet::new(
        Pt::new(17.6, 24.1),
        Pt::new(18.0, 33.6),
        Pt::new(24.2, 28.6),
        FacetTone::Shadow,
    ),
    // 外沿补角 6 个切面
    TriFacet::new(
        Pt::new(18.0, 2.4),
        Pt::new(4.2, 10.2),
        Pt::new(11.8, 7.4),
        FacetTone::Brightest,
    ),
    TriFacet::new(
        Pt::new(18.0, 2.4),
        Pt::new(24.2, 7.4),
        Pt::new(31.8, 10.2),
        FacetTone::Warm,
    ),
    TriFacet::new(
        Pt::new(4.2, 10.2),
        Pt::new(4.2, 25.8),
        Pt::new(5.8, 18.0),
        FacetTone::Light,
    ),
    TriFacet::new(
        Pt::new(31.8, 10.2),
        Pt::new(30.2, 18.0),
        Pt::new(31.8, 25.8),
        FacetTone::Deep,
    ),
    TriFacet::new(
        Pt::new(4.2, 25.8),
        Pt::new(18.0, 33.6),
        Pt::new(11.8, 28.6),
        FacetTone::Deep,
    ),
    TriFacet::new(
        Pt::new(31.8, 25.8),
        Pt::new(24.2, 28.6),
        Pt::new(18.0, 33.6),
        FacetTone::Shadow,
    ),
    // 中圈 6 个星芒过渡三角切面
    TriFacet::new(
        Pt::new(11.4, 13.7),
        Pt::new(17.4, 10.5),
        Pt::new(11.8, 7.4),
        FacetTone::Brightest,
    ),
    TriFacet::new(
        Pt::new(17.4, 10.5),
        Pt::new(23.3, 13.7),
        Pt::new(24.2, 7.4),
        FacetTone::Light,
    ),
    TriFacet::new(
        Pt::new(11.6, 20.8),
        Pt::new(11.4, 13.7),
        Pt::new(5.8, 18.0),
        FacetTone::Light,
    ),
    TriFacet::new(
        Pt::new(23.3, 13.7),
        Pt::new(23.5, 20.8),
        Pt::new(30.2, 18.0),
        FacetTone::Mid,
    ),
    TriFacet::new(
        Pt::new(17.6, 24.1),
        Pt::new(11.6, 20.8),
        Pt::new(11.8, 28.6),
        FacetTone::Mid,
    ),
    TriFacet::new(
        Pt::new(23.5, 20.8),
        Pt::new(17.6, 24.1),
        Pt::new(24.2, 28.6),
        FacetTone::Deep,
    ),
];

const CORE_HEX: [Pt; 6] = [
    Pt::new(17.4, 10.5),
    Pt::new(23.3, 13.7),
    Pt::new(23.5, 20.8),
    Pt::new(17.6, 24.1),
    Pt::new(11.6, 20.8),
    Pt::new(11.4, 13.7),
];

const RIDGE_SEGMENTS: [(Pt, Pt); 24] = [
    // 中心六边形晶棱
    (Pt::new(17.4, 10.5), Pt::new(23.3, 13.7)),
    (Pt::new(23.3, 13.7), Pt::new(23.5, 20.8)),
    (Pt::new(23.5, 20.8), Pt::new(17.6, 24.1)),
    (Pt::new(17.6, 24.1), Pt::new(11.6, 20.8)),
    (Pt::new(11.6, 20.8), Pt::new(11.4, 13.7)),
    (Pt::new(11.4, 13.7), Pt::new(17.4, 10.5)),
    // 上折线
    (Pt::new(11.8, 7.4), Pt::new(17.4, 10.5)),
    (Pt::new(17.4, 10.5), Pt::new(24.2, 7.4)),
    // 左折线
    (Pt::new(11.8, 7.4), Pt::new(11.4, 13.7)),
    (Pt::new(11.4, 13.7), Pt::new(5.8, 18.0)),
    (Pt::new(5.8, 18.0), Pt::new(11.6, 20.8)),
    (Pt::new(11.6, 20.8), Pt::new(11.8, 28.6)),
    // 右折线
    (Pt::new(24.2, 7.4), Pt::new(23.3, 13.7)),
    (Pt::new(23.3, 13.7), Pt::new(30.2, 18.0)),
    (Pt::new(30.2, 18.0), Pt::new(23.5, 20.8)),
    (Pt::new(23.5, 20.8), Pt::new(24.2, 28.6)),
    // 下折线
    (Pt::new(11.8, 28.6), Pt::new(17.6, 24.1)),
    (Pt::new(17.6, 24.1), Pt::new(24.2, 28.6)),
    // 外放射晶棱
    (Pt::new(17.4, 10.5), Pt::new(18.0, 2.4)),
    (Pt::new(17.6, 24.1), Pt::new(18.0, 33.6)),
    (Pt::new(11.4, 13.7), Pt::new(4.2, 10.2)),
    (Pt::new(23.3, 13.7), Pt::new(31.8, 10.2)),
    (Pt::new(11.6, 20.8), Pt::new(4.2, 25.8)),
    (Pt::new(23.5, 20.8), Pt::new(31.8, 25.8)),
];

const STAR_FLARE: [Pt; 8] = [
    Pt::new(12.2, 8.4),
    Pt::new(12.9, 10.4),
    Pt::new(14.9, 11.1),
    Pt::new(12.9, 11.8),
    Pt::new(12.2, 13.8),
    Pt::new(11.5, 11.8),
    Pt::new(9.5, 11.1),
    Pt::new(11.5, 10.4),
];

/// 在 `36×36` 矢量坐标系下评估单个子像素点的精确颜色。
fn sample_crystal_point(p: Pt) -> Rgba {
    let mut color = Rgba {
        r: 0.0,
        g: 0.0,
        b: 0.0,
        a: 0.0,
    };

    // 1. 底层柔和金色魔晶光晕
    let glow_dx = p.x - 18.0;
    let glow_dy = p.y - 18.6;
    if glow_dx * glow_dx + glow_dy * glow_dy <= 14.6 * 14.6 {
        color = Rgba::from_hex(0xF59E0B, 0.18).over(color);
    }

    let dx = p.x - 18.0;
    let dy = p.y - 18.0;
    let r_sq = dx * dx + dy * dy;
    let r = r_sq.sqrt();

    // 2. 裁剪于正圆球体内部的多面体宝石切面与体积光影
    if r <= 14.4 {
        let mut sphere_color = Rgba::from_hex(0xD97706, 1.0);

        if point_in_polygon(p, &CORE_HEX) {
            // 中央正六边形魔晶能量发光台面（cx=38%, cy=35%, r=70% of bbox [11.4..23.5] x [10.5..24.1]）
            let core_cx = 11.4 + 0.38 * (23.5 - 11.4);
            let core_cy = 10.5 + 0.35 * (24.1 - 10.5);
            let core_r = 0.70 * (24.1 - 10.5);
            let d = ((p.x - core_cx).hypot(p.y - core_cy)) / core_r;
            sphere_color = sample_stops(
                &[
                    (0.0, Rgba::from_hex(0xFFFFFF, 1.0)),
                    (0.30, Rgba::from_hex(0xFEF9C3, 1.0)),
                    (0.72, Rgba::from_hex(0xFBBF24, 1.0)),
                    (1.0, Rgba::from_hex(0xEA580C, 1.0)),
                ],
                d,
            );
        } else {
            // 逆序匹配确保上层过渡切面优先覆盖外圈切面
            for facet in FACETS.iter().rev() {
                if facet.contains(p) {
                    sphere_color = facet.color_at(p);
                    break;
                }
            }
        }

        // 球面宝石晶棱高光网格线
        let half_w_sq = (0.65_f32 * 0.5) * (0.65_f32 * 0.5);
        for &(a, b) in &RIDGE_SEGMENTS {
            if dist_sq_to_segment(p, a, b) <= half_w_sq {
                sphere_color = Rgba::from_hex(0xFFFFFF, 0.68).over(sphere_color);
                break;
            }
        }

        // 三维球体明暗曲率光影罩层（cx=32%, cy=28%, r=74% of sphere bbox [3.5..32.5]）
        let shade_cx = 3.5 + 0.32 * 29.0;
        let shade_cy = 3.5 + 0.28 * 29.0;
        let shade_r = 0.74 * 29.0;
        let shade_t = (p.x - shade_cx).hypot(p.y - shade_cy) / shade_r;
        let shade = sample_stops(
            &[
                (0.0, Rgba::from_hex(0xFFFFFF, 0.32)),
                (0.52, Rgba::from_hex(0xF59E0B, 0.0)),
                (0.84, Rgba::from_hex(0x92400E, 0.22)),
                (1.0, Rgba::from_hex(0x451A03, 0.42)),
            ],
            shade_t,
        );
        sphere_color = shade.over(sphere_color);
        color = sphere_color.over(color);
    }

    // 3. 球体外轮廓精密切割鎏金圈线
    if (r - 14.1).abs() <= 1.05 * 0.5 {
        // 线性渐变 (12%, 10%) -> (88%, 90%) on circle bbox [3.9..32.1]
        let x0 = 3.9 + 0.12 * 28.2;
        let y0 = 3.9 + 0.10 * 28.2;
        let x1 = 3.9 + 0.88 * 28.2;
        let y1 = 3.9 + 0.90 * 28.2;
        let vx = x1 - x0;
        let vy = y1 - y0;
        let t = ((p.x - x0) * vx + (p.y - y0) * vy) / (vx * vx + vy * vy);
        let rim = sample_stops(
            &[
                (0.0, Rgba::from_hex(0xFDE047, 1.0)),
                (0.45, Rgba::from_hex(0xD97706, 1.0)),
                (1.0, Rgba::from_hex(0x78350F, 1.0)),
            ],
            t,
        );
        color = rim.over(color);
    }

    // 4. 内圈柔白折射高光环
    if (r - 13.2).abs() <= 0.55 * 0.5 {
        color = Rgba::from_hex(0xFFFFFF, 0.32).over(color);
    }

    // 5. 左上球面星芒折射高光点
    if p.x >= 9.5 && p.x <= 14.9 && p.y >= 8.4 && p.y <= 13.8 && point_in_polygon(p, &STAR_FLARE) {
        color = Rgba::from_hex(0xFFFFFF, 1.0).over(color);
    }

    color
}

/// 将球形金色魔晶石图标光栅化为指定正方形尺寸的直通 RGBA8 像素缓冲区。
///
/// 对小中尺寸（`< 256px`）使用 `4×4` 超采样抗锯齿（16 采样/像素），
/// 对超大打包尺寸（`>= 256px`）使用 `2×2` 超采样兼顾清晰度与构建速度。
pub fn render_crystal_rgba(size: u32) -> Vec<u8> {
    assert!(size > 0, "图标尺寸必须大于 0");
    let samples: u32 = if size >= 256 { 2 } else { 4 };
    let inv_samples = 1.0 / (samples * samples) as f32;
    let scale = 36.0 / size as f32;

    let mut rgba = vec![0u8; (size * size * 4) as usize];

    for py in 0..size {
        for px in 0..size {
            // 采用预乘 Alpha 累加平均，避免透明边界出现暗边色溢
            let mut sum_r = 0.0_f32;
            let mut sum_g = 0.0_f32;
            let mut sum_b = 0.0_f32;
            let mut sum_a = 0.0_f32;

            for sy in 0..samples {
                let fy = (py as f32 + (sy as f32 + 0.5) / samples as f32) * scale;
                for sx in 0..samples {
                    let fx = (px as f32 + (sx as f32 + 0.5) / samples as f32) * scale;
                    let c = sample_crystal_point(Pt::new(fx, fy));
                    sum_r += c.r * c.a;
                    sum_g += c.g * c.a;
                    sum_b += c.b * c.a;
                    sum_a += c.a;
                }
            }

            let out_a = (sum_a * inv_samples).clamp(0.0, 1.0);
            let idx = ((py * size + px) * 4) as usize;
            if out_a > 1e-5 {
                let inv_a = inv_samples / out_a;
                rgba[idx] = ((sum_r * inv_a).clamp(0.0, 1.0) * 255.0).round() as u8;
                rgba[idx + 1] = ((sum_g * inv_a).clamp(0.0, 1.0) * 255.0).round() as u8;
                rgba[idx + 2] = ((sum_b * inv_a).clamp(0.0, 1.0) * 255.0).round() as u8;
                rgba[idx + 3] = (out_a * 255.0).round() as u8;
            }
        }
    }

    rgba
}

/// 生成供系统托盘与带标题栏设置窗复用的高清彩色 RGBA 图标（64×64，兼顾常规屏与高分屏缩放）。
///
/// 通过 `OnceLock` 在整个进程生命周期内仅光栅化一次并缓存 16 KB 像素数据，
/// 避免重复打开窗口时再次执行 4×4 超采样几何计算增加弹出延迟。
pub fn tray_icon_rgba() -> (Vec<u8>, u32, u32) {
    const SIZE: u32 = 64;
    static CACHE: OnceLock<Vec<u8>> = OnceLock::new();
    let rgba = CACHE.get_or_init(|| render_crystal_rgba(SIZE)).clone();
    (rgba, SIZE, SIZE)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_expected_dimensions_and_golden_center() {
        let size = 64;
        let rgba = render_crystal_rgba(size);
        assert_eq!(rgba.len(), (size * size * 4) as usize);

        // 四角应完全透明
        assert_eq!(rgba[3], 0);
        let br_idx = ((size * size - 1) * 4) as usize;
        assert_eq!(rgba[br_idx + 3], 0);

        // 球体中心应为不透明的明亮暖金/白金能量核
        let c_idx = (((size / 2) * size + (size / 2)) * 4) as usize;
        let (r, g, b, a) = (
            rgba[c_idx],
            rgba[c_idx + 1],
            rgba[c_idx + 2],
            rgba[c_idx + 3],
        );
        assert_eq!(a, 255);
        assert!(r >= 220, "中心红色分量应偏高（金色高光），实际: {r}");
        assert!(g >= 180, "中心绿色分量应偏高（金色高光），实际: {g}");
        assert!(r >= b, "中心应呈暖金色调，实际 RGB=({r},{g},{b})");
    }

    #[test]
    fn supports_multiple_packaging_sizes() {
        for &size in &[16u32, 24, 32, 48, 128] {
            let rgba = render_crystal_rgba(size);
            assert_eq!(rgba.len(), (size * size * 4) as usize);
            assert!(rgba.as_chunks::<4>().0.iter().any(|px| px[3] == 255));
        }
    }

    #[test]
    fn tray_icon_rgba_reuses_cached_64px_bitmap() {
        let (first, w1, h1) = tray_icon_rgba();
        let (second, w2, h2) = tray_icon_rgba();
        assert_eq!((w1, h1), (64, 64));
        assert_eq!((w2, h2), (64, 64));
        assert_eq!(first.len(), 64 * 64 * 4);
        assert_eq!(first, second);
    }
}
