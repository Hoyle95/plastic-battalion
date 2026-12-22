#include "common.slang"

float tile_noise(float2 p, float2 period, float seed)
{
    float2 i = floor(p);
    float2 f = p - i;
    f = f * f * (3.0 - 2.0 * f);
    float2 a = fmod(i + period * 8.0, period);
    float2 b = fmod(i + 1.0 + period * 8.0, period);
    float top = lerp(hash(a + seed), hash(float2(b.x, a.y) + seed), f.x);
    float low = lerp(hash(float2(a.x, b.y) + seed), hash(b + seed), f.x);
    return lerp(top, low, f.y);
}

float fibres(float2 uv, float2 period, float seed)
{
    float sum = 0.0;
    float weight = 0.5;
    for (int i = 0; i < 5; i++)
    {
        sum += weight * tile_noise(uv * period, period, seed + i * 19.7);
        period *= 2.0;
        weight *= 0.5;
    }
    return sum;
}

struct Wood
{
    float3 color;
    float rough;
    float height;
};

Wood wood(float2 uv)
{
    float plank = floor(uv.y * 5.0);
    float across = frac(uv.y * 5.0);
    float seed = plank * 37.0 + 5.0;
    float shift = hash(float2(plank, 4.0));
    float warp = fibres(uv + float2(shift, 0.0), float2(2.0, 20.0), seed);
    float rings = across * 3.2 + warp * 3.4 + shift * 9.0;
    float band = abs(frac(rings) * 2.0 - 1.0);
    band = smoothstep(0.05, 0.95, band);
    float fine = fibres(uv, float2(12.0, 320.0), seed + 91.0);
    float pores = smoothstep(0.66, 0.8, tile_noise(uv * float2(60.0, 900.0), float2(60.0, 900.0), seed + 7.0));
    pores *= smoothstep(0.2, 0.9, 1.0 - band);
    float gap = smoothstep(0.0, 0.006, min(across, 1.0 - across));
    float3 pale = float3(0.80, 0.55, 0.32);
    float3 dark = float3(0.55, 0.31, 0.15);
    Wood w;
    w.color = lerp(dark, pale, saturate(band * 0.6 + fine * 0.62 - 0.08));
    w.color *= 0.88 + 0.22 * hash(float2(plank, 11.0));
    w.color *= 1.0 - pores * 0.35;
    w.color *= lerp(0.3, 1.0, gap);
    w.rough = 0.4 + 0.16 * fine + pores * 0.2 - band * 0.05;
    w.height = fine * 0.5 + band * 0.25 - pores * 0.7 + gap * 2.5;
    return w;
}

[shader("compute")]
[numthreads(8, 8, 1)]
void main(uint2 id : SV_DispatchThreadID)
{
    if (push.source == 0)
    {
        float2 uv = (id + 0.5) / push.size;
        float e = 1.0 / push.size.x;
        Wood w = wood(uv);
        float dx = wood(uv + float2(e, 0.0)).height - w.height;
        float dy = wood(uv + float2(0.0, e)).height - w.height;
        images[push.target][id] = float4(sqrt(w.color * w.color), w.rough);
        images[push.target + 1][id] = float4(saturate(0.5 - float2(dx, dy) * 0.55), 0.0, 1.0);
    }
}
