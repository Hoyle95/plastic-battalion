struct RingVarying
{
    float4 clip : SV_Position;
    float2 at : AT;
    float2 world : WORLD;
    nointerpolation float2 shape : SHAPE;
    nointerpolation float sort : SORT;
};
