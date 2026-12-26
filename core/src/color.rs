// sRGB ↔ CIELAB, D65 (2°). RGB 입력과 출력에서만 감마를 적용한다.
pub fn lab(rgb: [u8; 3]) -> [f32; 3] {
    let [r, g, b] = rgb.map(|x| {
        let c = x as f32 / 255.;
        if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    });
    let [x, y, z] = [
        (0.4124564 * r + 0.3575761 * g + 0.1804375 * b) / 0.95047,
        0.2126729 * r + 0.7151522 * g + 0.072175 * b,
        (0.0193339 * r + 0.119192 * g + 0.9503041 * b) / 1.08883,
    ]
    .map(|v| {
        if v > 216. / 24389. {
            v.cbrt()
        } else {
            (24389. / 27. * v + 16.) / 116.
        }
    });
    [116. * y - 16., 500. * (x - y), 200. * (y - z)]
}

fn linear(l: f32, a: f32, b: f32) -> [f32; 3] {
    let t = (l + 16.) / 116.;
    let [x, y, z] = [t + a / 500., t, t - b / 200.].map(|s| {
        if s > 6. / 29. {
            s * s * s
        } else {
            (116. * s - 16.) * 27. / 24389.
        }
    });
    let (x, z) = (0.95047 * x, 1.08883 * z);
    [
        3.2404542 * x - 1.5371385 * y - 0.4985314 * z,
        -0.969266 * x + 1.8760108 * y + 0.041556 * z,
        0.0556434 * x - 0.2040259 * y + 1.0572252 * z,
    ]
}

fn gamut(l: f32, a: f32, b: f32) -> [u8; 3] {
    if l == 0. {
        return [0; 3];
    }
    if l == 100. {
        return [255; 3];
    }
    let (mut lo, mut hi) = (0., 200.);
    if a != 0. || b != 0. {
        for _ in 0..20 {
            let mid = (lo + hi) * 0.5;
            if linear(l, a * mid, b * mid)
                .iter()
                .all(|x| (0.0..=1.).contains(x))
            {
                lo = mid
            } else {
                hi = mid
            }
        }
    }
    linear(l, a * lo, b * lo).map(|v| {
        let s = if v <= 0.0031308 {
            12.92 * v
        } else {
            1.055 * v.powf(1. / 2.4) - 0.055
        };
        (s * 255.).round() as u8
    })
}

pub fn rap(rgb: [u8; 3], degree: f32) -> (usize, [[u8; 3]; 4]) {
    let [l, a, b] = lab(rgb);
    let levels = [0., 25., 100., 75.];
    let k = (0..4)
        .min_by_key(|&i| (levels[i] - l).abs().to_bits())
        .unwrap();
    let chroma = a.hypot(b);
    let (a, b) = if chroma < 1. {
        (0., 0.)
    } else {
        (a / chroma, b / chroma)
    };
    let (s, c) = degree.to_radians().sin_cos();
    let mut colors = [[0; 3]; 4];
    colors[k] = rgb;
    for i in 1..4 {
        let j = (i + k) % 4;
        let rotate = if k % 2 == 0 { i >= 2 } else { i <= 2 };
        colors[j] = if rotate {
            gamut(levels[j], c * a - s * b, s * a + c * b)
        } else {
            gamut(levels[j], a, b)
        };
    }
    (k, colors)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn verify(rgb: [u8; 3], idx: usize, expected: [[u8; 3]; 4]) {
        let (k, palette) = rap(rgb, 180.);
        assert_eq!(k, idx);
        for (a, b) in palette
            .into_iter()
            .flatten()
            .zip(expected.into_iter().flatten())
        {
            assert!(a.abs_diff(b) <= 2, "{palette:?}");
        }
    }
    #[test]
    fn at01() {
        verify(
            [255, 220, 40],
            2,
            [[0; 3], [0, 61, 106], [255, 220, 40], [214, 183, 0]],
        )
    }
    #[test]
    fn at02() {
        verify(
            [30, 60, 160],
            1,
            [[0; 3], [30, 60, 160], [255; 3], [157, 200, 0]],
        )
    }
    #[test]
    fn at03() {
        verify(
            [200, 80, 60],
            1,
            [[0; 3], [200, 80, 60], [255; 3], [0, 203, 229]],
        )
    }
    #[test]
    fn at04() {
        verify([120; 3], 3, [[0; 3], [59; 3], [255; 3], [120; 3]])
    }
}
