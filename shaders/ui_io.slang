struct UiVarying
{
    float4 clip : SV_Position;
    float2 at : PLACE;
    nointerpolation float2 size : SIZE;
    nointerpolation float4 data : DATA;
    nointerpolation uint4 paint : PAINT;
};
