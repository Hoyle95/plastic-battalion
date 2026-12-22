#include "text_io.slang"

bool lit(uint2 bits, int2 c)
{
    if (any(c < 0) || c.x > 4 || c.y > 6)
        return false;
    uint i = c.x * 7 + c.y;
    return ((i < 32 ? bits.x >> i : bits.y >> (i - 32)) & 1) != 0;
}

[shader("fragment")]
float4 fragment_main(TextVarying v) : SV_Target
{
    if ((v.bits.y >> 31) != 0)
        return float4(0.78, 1.0, 0.45, float(v.bits.y & 255) / 255.0);
    int2 c = int2(floor(v.cell));
    if (lit(v.bits, c))
        return float4(1.0, 0.98, 0.92, 1.0);
    return float4(0.0, 0.0, 0.0, 0.45);
}
