//! حكم نمو PSS لاختبار soak (H5): وسيط نافذتي أول/آخر
//! 25% بعد الإحماء وميل نصف ثانٍ، بحد صارم لا يُخفَّض.
//! كتب الوحدة gpt-6.1-sol عبر JarvisAI 2026-12-19
//! وراجعها Muse واختبرها حرفيًا قبل الدمج
//! (`docs/SOL-ONYX-RUST-AR.md`). مستدعيها المقصود
//! حزام soak؛ لا ادعاء إغلاق H5 قبل إعادة soak فعلي.

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PssVerdict {
    pub growth_mb: f64,
    pub second_half_slope_mb_per_min: f64,
    pub peak_mb: f64,
    pub pass: bool,
}

/// يحسب الحكم على الفترة الممتدة من أول عينة بعد الإحماء إلى آخر عينة.
/// حدود النوافذ شاملة، ويجب أن تكون العينات مرتبة زمنيًا ترتيبًا غير تنازلي.
pub fn pss_verdict(samples: &[(f64, f64)], warmup_s: f64, limit_mb: f64) -> Option<PssVerdict> {
    if !warmup_s.is_finite() || !limit_mb.is_finite() {
        return None;
    }

    // تُفحص صلاحية جميع المدخلات، حتى العينات التي سيستبعدها الإحماء.
    if samples
        .iter()
        .any(|&(t, pss)| !t.is_finite() || !pss.is_finite() || pss < 0.0)
        || samples.windows(2).any(|w| w[0].0 > w[1].0)
    {
        return None;
    }

    let start = samples.iter().position(|&(t, _)| t >= warmup_s)?;
    let retained = &samples[start..];

    if retained.len() < 4 {
        return None;
    }

    let first_t = retained.first()?.0;
    let last_t = retained.last()?.0;
    let duration = last_t - first_t;

    if !duration.is_finite() || duration <= 0.0 {
        return None;
    }

    let mut first_window = Vec::new();
    let mut last_window = Vec::new();
    let mut peak_mb = 0.0_f64;

    for &(t, pss) in retained {
        let elapsed = t - first_t;
        if elapsed <= duration * 0.25 {
            first_window.push(pss);
        }
        if elapsed >= duration * 0.75 {
            last_window.push(pss);
        }
        peak_mb = peak_mb.max(pss);
    }

    // تحتوي كل نافذة على طرف الفترة على الأقل.
    let growth_mb = median(&mut last_window)? - median(&mut first_window)?;

    let second_half: Vec<(f64, f64)> = retained
        .iter()
        .copied()
        .filter(|&(t, _)| t - first_t >= duration * 0.5)
        .collect();

    if second_half.len() < 2 {
        return None;
    }

    // تطبيع الزمن وPSS يقلل احتمال فيضان مجاميع الانحدار.
    // لا يغير ذلك انحدار المربعات الصغرى بعد تحويل الوحدات.
    let pss_scale = if peak_mb > 0.0 { peak_mb } else { 1.0 };
    let n = second_half.len() as f64;

    let (sum_x, sum_y) = second_half
        .iter()
        .fold((0.0, 0.0), |(sum_x, sum_y), &(t, pss)| {
            (sum_x + (t - first_t) / duration, sum_y + pss / pss_scale)
        });
    let mean_x = sum_x / n;
    let mean_y = sum_y / n;

    let mut sxx = 0.0;
    let mut sxy = 0.0;

    for &(t, pss) in &second_half {
        let dx = (t - first_t) / duration - mean_x;
        let dy = pss / pss_scale - mean_y;
        sxx += dx * dx;
        sxy += dx * dy;
    }

    if sxx <= 0.0 || !sxx.is_finite() || !sxy.is_finite() {
        return None;
    }

    let second_half_slope_mb_per_min = if sxy == 0.0 {
        0.0
    } else {
        (sxy / sxx) * (pss_scale / duration) * 60.0
    };

    if !growth_mb.is_finite() || !second_half_slope_mb_per_min.is_finite() {
        return None;
    }

    Some(PssVerdict {
        growth_mb,
        second_half_slope_mb_per_min,
        peak_mb,
        pass: growth_mb < limit_mb,
    })
}

fn median(values: &mut [f64]) -> Option<f64> {
    if values.is_empty() {
        return None;
    }

    // لا توجد NaN هنا؛ فكل القيم فُحصت مسبقًا.
    values.sort_unstable_by(|a, b| a.partial_cmp(b).unwrap());

    let middle = values.len() / 2;
    if values.len().is_multiple_of(2) {
        let lower = values[middle - 1];
        let upper = values[middle];
        // القيم غير سالبة، وهذه الصيغة تتجنب فيضان lower + upper.
        Some(lower + (upper - lower) * 0.5)
    } else {
        Some(values[middle])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn linear_samples() -> Vec<(f64, f64)> {
        (0..=8)
            .map(|i| (i as f64 * 60.0, 100.0 + i as f64))
            .collect()
    }

    fn assert_close(actual: f64, expected: f64) {
        let tolerance = 1e-10 * expected.abs().max(1.0);
        assert!(
            (actual - expected).abs() <= tolerance,
            "actual={actual}, expected={expected}"
        );
    }

    #[test]
    fn growth_below_limit_passes() {
        let verdict = pss_verdict(&linear_samples(), 0.0, 7.0).unwrap();
        assert_close(verdict.growth_mb, 6.0);
        assert_close(verdict.peak_mb, 108.0);
        assert!(verdict.pass);
    }

    #[test]
    fn growth_above_limit_fails() {
        let verdict = pss_verdict(&linear_samples(), 0.0, 5.0).unwrap();
        assert_close(verdict.growth_mb, 6.0);
        assert!(!verdict.pass);
    }

    #[test]
    fn growth_equal_to_limit_fails() {
        let verdict = pss_verdict(&linear_samples(), 0.0, 6.0).unwrap();
        assert_eq!(verdict.growth_mb, 6.0);
        assert!(!verdict.pass);
    }

    #[test]
    fn warmup_is_excluded_from_every_calculation() {
        let baseline = pss_verdict(&linear_samples(), 0.0, 7.0).unwrap();

        let mut samples = vec![(-120.0, 50_000.0), (-60.0, 20_000.0)];
        samples.extend(linear_samples());

        let verdict = pss_verdict(&samples, 0.0, 7.0).unwrap();
        assert_eq!(verdict, baseline);
    }

    #[test]
    fn plateau_has_zero_growth_and_slope() {
        let samples: Vec<_> = (0..=8).map(|i| (i as f64 * 60.0, 42.0)).collect();

        let verdict = pss_verdict(&samples, 0.0, 0.1).unwrap();
        assert_eq!(verdict.growth_mb, 0.0);
        assert_eq!(verdict.second_half_slope_mb_per_min, 0.0);
        assert_eq!(verdict.peak_mb, 42.0);
        assert!(verdict.pass);
    }

    #[test]
    fn positive_slope_is_in_mb_per_minute() {
        let times = [0.0, 5.0, 20.0, 30.0, 45.0, 65.0, 90.0, 120.0];
        let samples: Vec<_> = times.iter().map(|&t| (t, 10.0 + 0.1 * t)).collect();

        let verdict = pss_verdict(&samples, 0.0, 100.0).unwrap();
        assert_close(verdict.second_half_slope_mb_per_min, 6.0);
        assert_close(verdict.growth_mb, 9.25);
        assert_close(verdict.peak_mb, 22.0);
    }

    #[test]
    fn negative_slope_and_growth_are_preserved() {
        let samples: Vec<_> = (0..=8)
            .map(|i| (i as f64 * 60.0, 108.0 - i as f64))
            .collect();

        let verdict = pss_verdict(&samples, 0.0, 0.0).unwrap();
        assert_close(verdict.growth_mb, -6.0);
        assert_close(verdict.second_half_slope_mb_per_min, -1.0);
        assert!(verdict.pass);
    }

    #[test]
    fn even_window_medians_average_the_middle_values() {
        let samples = [(0.0, 2.0), (10.0, 6.0), (90.0, 12.0), (100.0, 20.0)];

        let verdict = pss_verdict(&samples, 0.0, 13.0).unwrap();
        assert_close(verdict.growth_mb, 12.0);
        assert_close(verdict.second_half_slope_mb_per_min, 48.0);
    }

    #[test]
    fn windows_are_time_based_not_sample_count_based() {
        let samples = [
            (0.0, 0.0),
            (1.0, 2.0),
            (2.0, 4.0),
            (3.0, 6.0),
            (4.0, 8.0),
            (80.0, 20.0),
            (90.0, 22.0),
            (100.0, 24.0),
        ];

        let verdict = pss_verdict(&samples, 0.0, 100.0).unwrap();
        assert_close(verdict.growth_mb, 18.0);
        assert_close(verdict.second_half_slope_mb_per_min, 12.0);
    }

    #[test]
    fn fewer_than_four_retained_samples_is_invalid() {
        assert!(pss_verdict(&[], 0.0, 1.0).is_none());
        assert!(pss_verdict(&linear_samples()[..3], 0.0, 1.0).is_none());
        assert!(pss_verdict(&linear_samples(), 360.0, 1.0).is_none());
        assert!(pss_verdict(&linear_samples(), 1_000.0, 1.0).is_none());
    }

    #[test]
    fn zero_duration_and_decreasing_times_are_invalid() {
        let zero_duration = [(1.0, 1.0), (1.0, 2.0), (1.0, 3.0), (1.0, 4.0)];
        assert!(pss_verdict(&zero_duration, 0.0, 1.0).is_none());

        let decreasing = [(3.0, 1.0), (2.0, 2.0), (1.0, 3.0), (0.0, 4.0)];
        assert!(pss_verdict(&decreasing, 0.0, 1.0).is_none());
    }

    #[test]
    fn zero_second_half_time_variance_is_invalid() {
        let samples = [(0.0, 1.0), (1.0, 2.0), (4.0, 3.0), (4.0, 4.0)];
        assert!(pss_verdict(&samples, 0.0, 10.0).is_none());
    }

    #[test]
    fn nonfinite_inputs_and_negative_pss_are_invalid() {
        for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            let mut samples = linear_samples();
            samples[2].0 = bad;
            assert!(pss_verdict(&samples, 0.0, 10.0).is_none());

            let mut samples = linear_samples();
            samples[2].1 = bad;
            assert!(pss_verdict(&samples, 0.0, 10.0).is_none());

            assert!(pss_verdict(&linear_samples(), bad, 10.0).is_none());
            assert!(pss_verdict(&linear_samples(), 0.0, bad).is_none());
        }

        let mut samples = linear_samples();
        samples[0].1 = -1.0;
        // حتى القيمة الفاسدة الواقعة داخل الإحماء تفسد المدخلات.
        assert!(pss_verdict(&samples, 60.0, 10.0).is_none());
    }

    #[test]
    fn zero_pss_is_valid() {
        let samples = [(0.0, 0.0), (1.0, 0.0), (2.0, 0.0), (3.0, 0.0)];
        let verdict = pss_verdict(&samples, 0.0, 1.0).unwrap();

        assert_eq!(verdict.growth_mb, 0.0);
        assert_eq!(verdict.second_half_slope_mb_per_min, 0.0);
        assert_eq!(verdict.peak_mb, 0.0);
        assert!(verdict.pass);
    }
}
