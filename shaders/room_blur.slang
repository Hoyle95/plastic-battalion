#include "common.slang"

[shader("compute")]
[numthreads(8, 8, 1)]
void main(uint2 id : SV_DispatchThreadID)
{
    float2 size = push.globals.half_resolution;
    if (any(float2(id) >= size))
        return;
    float2 at = float2(id) + 0.5;
    if (buried(at, push.size.x))
    {
        images[push.target][id] = 0.0;
        return;
    }
    float3 sum = 0.0;
    float weight = 0.0;
    for (int i = -6; i <= 6; i += 2)
    {
        float w = exp(-0.125 * i * i);
        sum += w * textures[push.source].SampleLevel(linear_clamp, (at + push.center.xy * i) / size, 0).rgb;
        weight += w;
    }
    images[push.target][id] = float4(sum / weight, 1.0);
}
