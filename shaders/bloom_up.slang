#include "common.slang"

[shader("compute")]
[numthreads(8, 8, 1)]
void main(uint2 id : SV_DispatchThreadID)
{
    float2 uv = (id + 0.5) / push.size;
    float2 t = 1.0 / push.size;
    float3 c = textures[push.source].SampleLevel(linear_clamp, uv, 0).rgb * 0.25;
    float2 offsets[4] = { float2(-1, -1), float2(1, -1), float2(-1, 1), float2(1, 1) };
    for (int i = 0; i < 4; i++)
        c += textures[push.source].SampleLevel(linear_clamp, uv + offsets[i] * t * 1.5, 0).rgb * 0.1875;
    images[push.target][id] = float4(lerp(images[push.target][id].rgb, c, 0.55), 1.0);
}
