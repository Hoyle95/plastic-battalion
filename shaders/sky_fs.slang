#include "common.slang"

[shader("fragment")]
float4 fragment_main(float4 p : SV_Position) : SV_Target
{
    return float4(textures[ROOM].SampleLevel(linear_clamp, p.xy / push.globals.resolution, 0).rgb, 1.0);
}
