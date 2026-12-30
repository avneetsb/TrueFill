#include <metal_stdlib>
using namespace metal;

struct Black76Input {
    float forward;
    float strike;
    float time_years;
    float rate;
    float sigma;
    float is_call;
    float pad0;
    float pad1;
};

struct Black76GreeksOutput {
    float price;
    float delta;
    float gamma;
    float vega;
    float theta;
    uint needs_cpu_f64;
};

struct df32 {
    float hi;
    float lo;
};

inline df32 quick_two_sum(float a, float b) {
    float s = a + b;
    float e = b - (s - a);
    return df32{s, e};
}

inline df32 two_sum(float a, float b) {
    float s = a + b;
    float bb = s - a;
    float e = (a - (s - bb)) + (b - bb);
    return df32{s, e};
}

inline df32 two_prod(float a, float b) {
    float p = a * b;
    float e = fma(a, b, -p);
    return df32{p, e};
}

inline df32 df_add(df32 a, df32 b) {
    df32 s = two_sum(a.hi, b.hi);
    s.lo += a.lo + b.lo;
    return quick_two_sum(s.hi, s.lo);
}

inline df32 df_sub(df32 a, df32 b) {
    return df_add(a, df32{-b.hi, -b.lo});
}

inline df32 df_mul(df32 a, df32 b) {
    df32 p = two_prod(a.hi, b.hi);
    p.lo += a.hi * b.lo + a.lo * b.hi;
    return quick_two_sum(p.hi, p.lo);
}

inline float norm_pdf_f32(float x) {
    return 0.3989422804014327f * exp(-0.5f * x * x);
}

inline float norm_cdf_f32(float x) {
    float z = fabs(x) * 0.70710678118654752f;
    float t = 1.0f / (1.0f + 0.3275911f * z);
    float poly = (((((1.061405429f * t - 1.453152027f) * t) + 1.421413741f) * t
                 - 0.284496736f) * t + 0.254829592f) * t;
    float erfc_z = poly * exp(-z * z);
    return (x >= 0.0f) ? (1.0f - 0.5f * erfc_z) : (0.5f * erfc_z);
}

kernel void black76_greeks_batch(
    device const Black76Input* inputs [[buffer(0)]],
    device Black76GreeksOutput* outputs [[buffer(1)]],
    constant uint& count [[buffer(2)]],
    uint gid [[thread_position_in_grid]])
{
    if (gid >= count) {
        return;
    }
    Black76Input inp = inputs[gid];
    float F = inp.forward;
    float K = inp.strike;
    float T = inp.time_years;
    float r = inp.rate;
    float sig = inp.sigma;
    bool is_call = (inp.is_call >= 0.5f);
    float df = exp(-r * max(T, 0.0f));

    if (T <= 0.0f || sig <= 0.0f || F <= 0.0f || K <= 0.0f) {
        float intr = is_call ? max(F - K, 0.0f) : max(K - F, 0.0f);
        float dlt = 0.0f;
        if (F > K && is_call) dlt = df;
        else if (K > F && !is_call) dlt = -df;
        outputs[gid] = Black76GreeksOutput{df * intr, dlt, 0.0f, 0.0f, 0.0f, 0u};
        return;
    }

    float sqrt_t = sqrt(T);
    float vol_sqrt_t = sig * sqrt_t;
    float u = (F - K) / (F + K);
    float log_fk = (fabs(u) < 0.25f)
        ? (2.0f * u * (1.0f + u * u * (0.33333334f + u * u * (0.2f + u * u * 0.14285715f))))
        : log(F / K);
    float d1 = (log_fk + 0.5f * sig * sig * T) / vol_sqrt_t;
    float d2 = d1 - vol_sqrt_t;

    // Dekker-Knuth double-float edge guard + CPU f64 tail verification for |d1| > 4.5 (covers |d1| > 6.0).
    if (fabs(d1) > 4.5f) {
        outputs[gid] = Black76GreeksOutput{0.0f, 0.0f, 0.0f, 0.0f, 0.0f, 1u};
        return;
    }

    float nd1 = norm_cdf_f32(d1);
    float nd2 = norm_cdf_f32(d2);
    float nmd1 = norm_cdf_f32(-d1);
    float nmd2 = norm_cdf_f32(-d2);
    float pdf_d1 = norm_pdf_f32(d1);

    df32 term = is_call
        ? df_sub(df_mul(df32{F, 0.0f}, df32{nd1, 0.0f}), df_mul(df32{K, 0.0f}, df32{nd2, 0.0f}))
        : df_sub(df_mul(df32{K, 0.0f}, df32{nmd2, 0.0f}), df_mul(df32{F, 0.0f}, df32{nmd1, 0.0f}));
    float price = max(df * (term.hi + term.lo), 0.0f);
    float delta = is_call ? (df * nd1) : (-df * nmd1);
    float gamma = (df * pdf_d1) / (F * vol_sqrt_t);
    float vega = df * F * pdf_d1 * sqrt_t;
    float theta_core = -(df * F * pdf_d1 * sig) / (2.0f * sqrt_t);
    float theta = (theta_core + r * price) / 365.0f;

    // Guard against f32 F*N(d1)-K*N(d2) cancellation where |err|/price can exceed 1e-5.
    uint flag = (price < F * 0.025f) ? 1u : 0u;
    outputs[gid] = Black76GreeksOutput{price, delta, gamma, vega, theta, flag};
}
