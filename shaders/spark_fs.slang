#include "common.slang"
#include "spark_io.slang"

[shader("fragment")]
float4 fragment_main(SparkVarying v) : SV_Target
{
    float x = max(abs(v.at.x) - v.reach, 0.0);
    float fade = saturate(1.0 - sqrt(x * x + v.at.y * v.at.y));
    return float4(squeeze(v.color.rgb), fade * fade * (3.0 - 2.0 * fade) * v.color.a);
}
