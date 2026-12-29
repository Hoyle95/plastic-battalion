#include "common.slang"

static const float TALL = 25.0;

float billow(float2 p, float rise)
{
    float drift = push.globals.drift;
    float2 at = p + float2(1.3, 0.5) * drift;
    float broad = value_noise(float3(at * 0.034, drift * 0.05));
    float puffs = value_noise(float3((p + float2(2.1, 0.9) * drift) * 0.085, rise * 0.1 - drift * 0.09));
    if (push.globals.quality == 0)
        return broad * 0.5 + puffs * 0.5;
    return broad * 0.42 + puffs * 0.38 + 0.2 * value_noise(float3((p + float2(2.8, 1.1) * drift) * 0.2, rise * 0.2 - drift * 0.2));
}

float crest(float unknown, float shape)
{
    return lerp(7.0, 19.0, saturate(unknown * 2.0 - 1.0)) * (0.62 + 0.66 * smoothstep(0.22, 0.78, shape)) * smoothstep(0.0, 0.45, unknown);
}

[shader("compute")]
[numthreads(8, 8, 1)]
void main(uint2 id : SV_DispatchThreadID)
{
    Globals* g = push.globals;
    if (any(id >= uint2(g.half_resolution)))
        return;
    int2 pixel = int2(id) * 2;
    float depth = smoke_depth(pixel);
    float2 ndc = (float2(pixel) + 0.5) / g.resolution * 2.0 - 1.0;
    float3 ray = g.forward + g.right * ndc.x - g.up * ndc.y;
    float3 eye = g.eye;
    float3 safe = select(abs(ray) < 1e-5, 1e-5, ray);
    float2 half_way = float2(g.haze_size) * 1.5 + 4.0;
    float3 a = (float3(-half_way.x, 0.0, -half_way.y) - eye) / safe;
    float3 b = (float3(half_way.x, TALL, half_way.y) - eye) / safe;
    float3 enter = min(a, b);
    float3 leave = max(a, b);
    float from = max(max(enter.x, enter.y), max(enter.z, 0.0));
    float to = min(min(leave.x, leave.y), min(leave.z, depth));
    if (to <= from)
    {
        images[push.target][id] = float4(0.0, 0.0, 0.0, depth);
        return;
    }
    uint most = g.quality > 1 ? 24 : g.quality > 0 ? 14 : 7;
    float whole = (to - from) * length(ray);
    uint steps = clamp(uint(whole * (g.quality > 1 ? 0.45 : g.quality > 0 ? 0.32 : 0.2)) + 1, 3, most);
    float pace = (to - from) / steps;
    float far = whole / steps;
    float jitter = ((((id.x + id.y & 3) << 2) + (id.x & 3)) + 0.5) / 16.0;
    float clear = 1.0;
    float centre = 0.0;
    float glow = 0.0;
    for (uint i = 0; i < steps && clear > 0.05; i++)
    {
        float t = from + pace * (i + jitter);
        float3 p = eye + ray * t;
        float unknown = field(p.xz, 1, 0.25);
        if (unknown < 0.02)
            continue;
        float shape = billow(p.xz, p.y);
        float top = crest(unknown, shape);
        float body = 1.0 - smoothstep(top * 0.35, top, p.y);
        float held = clear * (1.0 - exp(-body * smoothstep(0.05, 0.45, unknown) * 0.42 * far));
        clear -= held;
        centre += held * t;
        float high = saturate(p.y / max(top, 1.0));
        glow += held * high * high * smoothstep(0.25, 0.75, shape);
    }
    float held = 1.0 - clear;
    if (held < 0.002)
    {
        images[push.target][id] = float4(0.0, 0.0, 0.0, depth);
        return;
    }
    float3 p = eye + ray * (centre / held);
    float2 lean = normalize(g.sun_direction.xz) * 5.0;
    float relief = (billow(p.xz, p.y) - billow(p.xz + lean, p.y)) * 2.4;
    glow *= saturate(0.75 + relief) * 1.7;
    images[push.target][id] = float4(glow, glow * window_light(p), held, depth);
}
