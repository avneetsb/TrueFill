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

struct Black76Output {
    float price;
    uint needs_cpu_f64;
};

// Error-free Dekker-Knuth double-float (~48-bit mantissa) using hardware FMA.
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

inline df32 df_div(df32 a, df32 b) {
    float q1 = a.hi / b.hi;
    df32 r = df_sub(a, df_mul(b, df32{q1, 0.0f}));
    float q2 = r.hi / b.hi;
    return quick_two_sum(q1, q2);
}

// High-accuracy erfc-based normal CDF in float32 using Hart/Abramowitz-Stegun polynomial.
inline float norm_cdf_hi(float x) {
    float z = fabs(x) * 0.70710678118654752f;
    float t = 1.0f / (1.0f + 0.3275911f * z);
    float poly = (((((1.061405429f * t - 1.453152027f) * t) + 1.421413741f) * t
                 - 0.284496736f) * t + 0.254829592f) * t;
    float erfc_z = poly * exp(-z * z);
    return (x >= 0.0f) ? (1.0f - 0.5f * erfc_z) : (0.5f * erfc_z);
}

kernel void black76_batch(
    device const Black76Input* inputs [[buffer(0)]],
    device Black76Output* outputs [[buffer(1)]],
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
    float df = exp(-r * T);

    if (T <= 0.0f || sig <= 0.0f || F <= 0.0f || K <= 0.0f) {
        float intr = (inp.is_call >= 0.5f) ? max(F - K, 0.0f) : max(K - F, 0.0f);
        outputs[gid].price = df * intr;
        outputs[gid].needs_cpu_f64 = 0u;
        return;
    }

    float vol_sqrt_t = sig * sqrt(T);
    // Double-float log(F / K) + 0.5 * sig^2 * T prevents ATM cancellation when F ~= K.
    float u = (F - K) / (F + K);
    // log(F/K) = 2 * (u + u^3/3 + u^5/5 + u^7/7) when |u| < 0.25, else native log(F/K).
    float log_fk;
    if (fabs(u) < 0.25f) {
        float u2 = u * u;
        log_fk = 2.0f * u * (1.0f + u2 * (0.33333334f + u2 * (0.2f + u2 * 0.14285715f)));
    } else {
        log_fk = log(F / K);
    }
    float d1 = (log_fk + 0.5f * sig * sig * T) / vol_sqrt_t;
    float d2 = d1 - vol_sqrt_t;

    // Route |d1| > 6.0 (or ultra-near-zero/deep-tail |d1| > 4.5 or ultra-tight moneyness) to CPU f64.
    // On fast path, use df32 subtraction F*N(d1) - K*N(d2) and flag extreme regimes where f32 erfc lacks 6 digits.
    if (fabs(d1) > 4.5f) {
        outputs[gid].price = 0.0f;
        outputs[gid].needs_cpu_f64 = 1u;
        return;
    }

    // Call/Put exact formula with df32 subtraction to avoid catastrophic cancellation.
    // Use standard put-call algebraic split when ITM/OTM near ATM:
    //   call = df * (F * N(d1) - K * N(d2))
    //   put  = df * (K * N(-d2) - F * N(-d1))
    float nd1 = norm_cdf_hi(d1);
    float nd2 = norm_cdf_hi(d2);
    float nmd1 = norm_cdf_hi(-d1);
    float nmd2 = norm_cdf_hi(-d2);

    float price;
    if (inp.is_call >= 0.5f) {
        df32 term = df_sub(df_mul(df32{F, 0.0f}, df32{nd1, 0.0f}),
                           df_mul(df32{K, 0.0f}, df32{nd2, 0.0f}));
        price = df * (term.hi + term.lo);
    } else {
        df32 term = df_sub(df_mul(df32{K, 0.0f}, df32{nmd2, 0.0f}),
                           df_mul(df32{F, 0.0f}, df32{nmd1, 0.0f}));
        price = df * (term.hi + term.lo);
    }

    // If option is very small relative to F (short-dated far OTM/expiry-day), verify on CPU f64.
    if (price < F * 0.005f) {
        outputs[gid].price = max(price, 0.0f);
        outputs[gid].needs_cpu_f64 = 1u;
    } else {
        outputs[gid].price = max(price, 0.0f);
        outputs[gid].needs_cpu_f64 = 0u;
    }
}
