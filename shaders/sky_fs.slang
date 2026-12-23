#include "common.slang"

[shader("fragment")]
float4 fragment_main(float4 p : SV_Position) : SV_Target
{
    Globals* g = push.globals;
    float2 ndc = p.xy / g.resolution * 2.0 - 1.0;
    float3 d = g.forward + g.right * ndc.x - g.up * ndc.y;
    return float4(squeeze(cubes[1].SampleLevel(linear_clamp, d, 0).rgb), 1.0);
}
