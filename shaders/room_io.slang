struct Inside
{
    float4 clip : SV_Position;
    float3 world : WORLD;
    float3 normal : NORMAL;
    float3 color : COLOR;
    float3 light : LIGHT;
    float2 uv : UV;
    nointerpolation uint kind : KIND;
};
