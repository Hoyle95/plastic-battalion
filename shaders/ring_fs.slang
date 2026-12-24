#include "common.slang"
#include "ring_io.slang"

[shader("fragment")]
float4 fragment_main(RingVarying v) : SV_Target
{
    float r = length(v.at);
    float2 half_table = float2(push.globals.haze_size) * 1.5;
    if (v.sort > 0.0)
    {
        if (any(abs(v.world) > half_table))
            discard;
        float thin = max(fwidth(r), 0.0001);
        float wide = max(v.shape.x, thin * 1.5);
        float edge = smoothstep(1.0 + thin, 1.0, r) * smoothstep(1.0 - wide - thin, 1.0 - wide, r);
        if (v.sort == 2.0)
            edge *= step(frac(atan2(v.at.y, v.at.x) * 0.159155 * 48.0), 0.6);
        float3 tone = v.sort == 1.0 ? float3(3.0, 1.35, 0.25) : v.sort == 2.0 ? float3(0.7, 1.7, 3.2) : v.sort == 3.0 ? float3(3.2, 0.35, 0.2) : float3(0.6, 2.8, 1.1);
        float fill = v.sort == 3.0 ? 0.3 * step(r, 1.0) : v.sort == 4.0 ? 0.12 * smoothstep(0.8, 1.0, r) * step(r, 1.0) : 0.0;
        return float4(squeeze(tone), max(edge, fill) * v.shape.y);
    }
    float soft = max(fwidth(r), 0.02);
    float width = max(v.shape.x, soft);
    float line = smoothstep(1.0 + soft, 1.0, r) * smoothstep(1.0 - width - soft, 1.0 - width, r);
    return float4(squeeze(v.shape.y < 0.0 ? float3(3.0, 0.5, 0.25) : float3(1.5, 2.6, 0.75)), max(line, 0.16 * step(r, 1.0)) * abs(v.shape.y));
}
