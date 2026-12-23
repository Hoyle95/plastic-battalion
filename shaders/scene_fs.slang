#include "common.slang"
#include "scene_io.slang"

float slot(float a, float lo, float hi, float soft)
{
    return smoothstep(lo - soft, lo + soft, a) * (1.0 - smoothstep(hi - soft, hi + soft, a));
}

float window_light(float3 p)
{
    float3 s = push.globals.sun_direction;
    float t = (-190.0 - p.x) / s.x;
    float2 h = p.yz + s.yz * t;
    float soft = t * 0.0075;
    float open = slot(h.x, 0.0, 150.0, soft) * slot(h.y, -90.0, 90.0, soft);
    open *= 1.0 - slot(h.y, -47.5, -42.5, soft);
    open *= 1.0 - slot(h.y, -2.5, 2.5, soft);
    open *= 1.0 - slot(h.y, 42.5, 47.5, soft);
    open *= 1.0 - slot(h.x, 47.5, 52.5, soft);
    open *= 1.0 - slot(h.x, 97.5, 102.5, soft);
    return open;
}

float2 spiral(uint i, float count)
{
    float a = i * 2.39996323;
    return sqrt((i + 0.5) / count) * float2(cos(a), sin(a));
}

float3 sun_shadow(float3 p, float3 n)
{
    float texel = push.globals.sun_texel;
    float slope = 1.0 - saturate(dot(n, push.globals.sun_direction));
    float3 biased = p + n * (texel * (0.24 + 0.65 * slope) + 0.002);
    float4 s = mul(push.globals.sun_projection, float4(biased, 1.0));
    float2 uv = s.xy * 0.5 + 0.5;
    if (any(uv < 0.002) || any(uv > 0.998))
        return float3(1.0, 0.0, 0.0);
    float part = push.globals.shadow_part;
    uint quality = push.globals.quality;
    uint looks = quality > 1 ? 12 : quality > 0 ? 8 : 5;
    uint taps = quality > 1 ? 24 : quality > 0 ? 14 : 7;
    float world_to_uv = 0.5 / push.globals.shadow_reach;
    float range = push.globals.sun_range;
    float bias = 0.005 + texel * 0.12;
    float search = 0.6 * world_to_uv;
    float center = textures[SHADOW].SampleLevel(point_clamp, uv * part, 0).r;
    float hits = center < s.z - bias / range ? 1.0 : 0.0;
    float sum = center * hits;
    for (uint i = 0; i < looks; i++)
    {
        float d = textures[SHADOW].SampleLevel(point_clamp, (uv + spiral(i, looks) * search) * part, 0).r;
        if (d < s.z - (bias + 0.014) / range)
        {
            sum += d;
            hits += 1.0;
        }
    }
    if (hits == 0.0)
        return float3(1.0, 0.0, 0.0);
    float gap = (s.z - sum / hits) * range;
    float radius = clamp(gap * 0.035, texel * 0.85, 0.6) * world_to_uv;
    float lit = 0.0;
    for (uint i = 0; i < taps; i++)
        lit += textures[SHADOW].SampleCmpLevelZero(shadow_compare, (uv + spiral(i, taps) * radius) * part, s.z - bias / range);
    return float3(lit / taps, gap, hits / (looks + 1.0));
}

float screen_ao(float2 pixel, float depth)
{
    if (push.globals.quality == 0)
        return 1.0;
    float2 at = (pixel - 0.5) * 0.5;
    float2 base = (floor(at) + 1.0) / push.globals.half_resolution;
    float2 f = frac(at);
    float4 ao = textures[AO].GatherRed(linear_clamp, base);
    float4 z = textures[AO].GatherGreen(linear_clamp, base);
    float4 w = float4((1.0 - f.x) * f.y, f.x * f.y, f.x * (1.0 - f.y), (1.0 - f.x) * (1.0 - f.y)) + 0.001;
    float tolerance = max(0.03, depth * 4.0 * push.globals.up_slope / push.globals.resolution.y);
    float4 delta = (z - depth) / tolerance;
    w /= 1.0 + delta * delta;
    return dot(ao, w) / dot(w, 1.0);
}

float3 irradiance(float3 n)
{
    float4* sh = &push.globals.irradiance[0];
    float3 c = sh[0].rgb * 0.282095;
    c += sh[1].rgb * 0.488603 * n.y + sh[2].rgb * 0.488603 * n.z + sh[3].rgb * 0.488603 * n.x;
    c += sh[4].rgb * 1.092548 * n.x * n.y + sh[5].rgb * 1.092548 * n.y * n.z;
    c += sh[6].rgb * 0.315392 * (3.0 * n.z * n.z - 1.0) + sh[7].rgb * 1.092548 * n.x * n.z;
    c += sh[8].rgb * 0.546274 * (n.x * n.x - n.y * n.y);
    return max(c, 0.0);
}

float ggx(float nh, float rough)
{
    float a = rough * rough;
    float a2 = a * a;
    float d = nh * nh * (a2 - 1.0) + 1.0;
    return a2 / (PI * d * d);
}

float smith(float nl, float nv, float rough)
{
    float a = rough * rough;
    return 0.5 / max(lerp(2.0 * nl * nv, nl + nv, a), 1e-4);
}

float3 environment(float3 r, float rough)
{
    return cubes[0].SampleLevel(linear_clamp, r, sqrt(rough * rough) * 6.0).rgb;
}

float2 split_sum(float rough, float nv)
{
    float4 r = rough * float4(-1.0, -0.0275, -0.572, 0.022) + float4(1.0, 0.0425, 1.04, -0.04);
    float a = min(r.x * r.x, exp2(-9.28 * nv)) * r.x + r.y;
    return float2(-1.04, 1.04) * a + r.zw;
}

[shader("fragment")]
float4 fragment_main(Varying v) : SV_Target
{
    Instance item = push.instances[v.index];
    float3 n = normalize(v.normal);
    float3 eye = push.globals.eye - v.world;
    float distance = length(eye);
    float3 view = eye / distance;
    float3 sun = push.globals.sun_direction;

    float3 albedo = max(v.color.rgb, 0.0);
    float rough = v.surface.r;
    float metal = v.surface.g;
    float team = v.surface.b;
    float baked = saturate(v.color.a);
    float soft = 0.0;
    float detail = saturate(1.6 - distance * 0.022);

    if ((item.kind & 3) == 1)
    {
        float2 uv = v.world.xz / 38.0;
        float4 wood = textures[WOOD_COLOR].Sample(linear_repeat, uv);
        float4 bump = textures[WOOD_NORMAL].Sample(linear_repeat, uv);
        float4 close = textures[WOOD_COLOR].Sample(linear_repeat, uv * float2(5.0, 7.0));
        float broad = value_noise(float3(v.world.xz * float2(0.05, 0.11), 3.0));
        albedo = wood.rgb * wood.rgb * (0.82 + 0.36 * broad);
        albedo *= lerp(1.0, 0.72 + close.g * 0.62, 0.6 * detail);
        rough = clamp(wood.a + (broad - 0.5) * 0.12, 0.2, 0.9);
        float2 tilt = (bump.xy - 0.5) * 0.5;
        n = normalize(n + float3(tilt.x, 0.0, tilt.y) * abs(n.y));
    }
    else if (item.kind != 0 && team > 0.5)
    {
        albedo = item.tint;
        float hard = v.surface.r < 0.2 ? 1.0 : 0.0;
        soft = lerp(1.0, 0.22, hard);
        float3 p = v.local;
        float seam = p.x + 0.04 * sin(p.y * 2.3) + 0.05;
        float ridge = exp(-seam * seam * 5200.0) * step(0.24, p.y) * detail * ((item.kind & 16) != 0 || v.surface.a > 0.5 ? 0.0 : 1.0) * saturate(1.6 - fwidth(p.x) * 70.0);
        float3 own = float3(v.index % 61, v.index % 53, v.index % 47);
        float3 cell = p * 26.0 + own;
        float speckle = value_noise(cell);
        float smudge = value_noise(p * 2.1 + own * 3.0);
        float3 bend = float3(speckle, value_noise(cell + 17.3), value_noise(cell + 41.7)) - 0.5;
        float3 local_bend = bend * lerp(0.085, 0.006, hard) * detail + float3(sign(seam) * ridge * 0.35, 0.0, 0.0);
        n = normalize(n + rotate(item.rotation, local_bend));
        rough = clamp(lerp(0.33, 0.17, hard) + (smudge - 0.5) * lerp(0.16, 0.05, hard) + (speckle - 0.5) * lerp(0.06, 0.02, hard) * detail, 0.12, 0.6);
        albedo *= 1.0 + 0.12 * (smudge - 0.5) * (1.0 - hard);
        albedo = lerp(albedo, albedo * 1.18 + 0.01, ridge * 0.6);
        float edge = saturate(baked * 1.6 - 0.75);
        albedo *= 0.86 + 0.2 * edge;
        uint stage = (item.kind & 16) != 0 && item.kind >> 16 != 0 ? damage(item) : 0;
        if (stage != 0)
        {
            float top = broken(item, p.xz);
            float under = max(top - p.y, 0.0);
            float raw = 1.0 - smoothstep(0.12, 0.3, under);
            float2 slope = float2(broken(item, p.xz + float2(0.12, 0.0)), broken(item, p.xz + float2(0.0, 0.12))) - top;
            n = normalize(lerp(n, rotate(item.rotation, normalize(float3(-slope.x, 0.12, -slope.y))), raw));
            float cloud = value_noise(p * 0.55 + own) * 0.68 + value_noise(p * 2.4 + own) * 0.32;
            float burnt = smoothstep(0.74 - 0.12 * stage, 0.92 - 0.12 * stage, cloud);
            burnt = saturate(burnt + exp(-under * 0.9) * (0.45 + 0.6 * cloud));
            float crack = 1.0 - smoothstep(0.004, 0.02 + fwidth(p.y) * 0.3, abs(value_noise(p * 0.9 + own * 2.0) - 0.5));
            burnt = max(burnt, crack * (0.4 + 0.2 * stage));
            albedo = lerp(albedo, albedo * 0.1 + 0.008, burnt * 0.78);
            rough = lerp(rough, 0.75, burnt);
        }
    }
    else if (team > 0.5)
    {
        albedo = item.tint;
        float weave = value_noise(v.world * float3(38.0, 38.0, 38.0));
        albedo *= 0.88 + 0.2 * weave;
        if (abs(v.local.y) < 1.14 && (v.local.x > 10.9 || abs(v.local.z) > 7.9))
        {
            float page = value_noise(float3(v.local.y * 34.0, v.local.x * 0.12, v.local.z * 0.12));
            float thick = value_noise(float3(v.local.y * 9.0, v.local.x * 0.12, v.local.z * 0.12));
            page = lerp(thick * 0.5 + 0.25, page, saturate(1.5 - fwidth(v.local.y) * 34.0));
            albedo = float3(0.74, 0.68, 0.54) * (0.62 + 0.42 * page);
            rough = 0.9;
        }
    }

    float3 dx = ddx(n);
    float3 dy = ddy(n);
    float spread = min(0.35 * (dot(dx, dx) + dot(dy, dy)), 0.25);
    rough = pow(saturate(pow(rough, 4.0) + spread), 0.25);

    float nv = max(dot(n, view), 1e-3);
    float nl = dot(n, sun);
    float pane = window_light(v.world);
    float3 shade = pane > 0.001 ? sun_shadow(v.world, normalize(v.normal)) : float3(0.0, 1.0, 1.0);
    float3 light = push.globals.sun_color * pane;

    float3 half_way = normalize(view + sun);
    float nh = saturate(dot(n, half_way));
    float vh = saturate(dot(view, half_way));
    float3 f0 = lerp(0.045, albedo, metal);
    float3 fresnel = f0 + (1.0 - f0) * pow(1.0 - vh, 5.0);
    float3 diffuse = albedo * (1.0 - metal);

    float3 wrap = soft * float3(0.24, 0.24, 0.24) * saturate(albedo * 2.2 + 0.1);
    float3 facing = saturate((nl + wrap) / ((1.0 + wrap) * (1.0 + wrap)));
    float3 direct = diffuse / PI * facing * shade.x;
    direct += fresnel * ggx(nh, rough) * smith(saturate(nl), nv, rough) * saturate(nl) * shade.x;

    if (soft > 0.0)
    {
        float path = min(shade.y, v.thickness * 1.6);
        float3 absorb = 1.0 / max(albedo * 1.35, 0.02);
        float open = saturate(1.6 - shade.y / max(v.thickness * 1.5, 0.05));
        float3 through = lerp(exp(-v.thickness * absorb * 0.85), exp(-path * absorb * 0.85) * open, shade.z);
        float back = saturate(0.35 - nl * 0.75);
        float forward = 0.45 + 0.9 * pow(saturate(dot(-view, sun) * 0.5 + 0.5), 3.0);
        direct += sqrt(albedo) * through * back * forward * 0.2 * soft;
    }

    float near_ao = screen_ao(v.clip.xy, view_depth(v.clip.z));
    float ao = min(baked, near_ao) * near_ao;
    float3 tint_ao = max(ao, ((ao * (2.0404 * diffuse - 0.3324) + (-4.7951 * diffuse + 0.6417)) * ao + (2.7552 * diffuse + 0.6903)) * ao);
    float3 bounce = irradiance(n);
    if (soft > 0.0)
        bounce = lerp(bounce, irradiance(-n), exp(-v.thickness * 3.0) * 0.35 * saturate(albedo * 2.0));
    float3 ambient = diffuse * bounce / PI * tint_ao;

    float3 r = reflect(-view, n);
    float2 ab = split_sum(rough, nv);
    float hidden = saturate(pow(nv + ao, exp2(-16.0 * rough * rough - 1.0)) - 1.0 + ao);
    float below = 1.0 - 0.8 * saturate(-2.0 * n.y);
    ambient += environment(r, rough) * (f0 * ab.x + ab.y) * hidden * below;

    if ((item.kind & 3) == 2)
        ambient += float3(0.42, 0.85, 0.16) * (0.025 + 0.6 * pow(1.0 - nv, 2.5));
    if ((item.kind & 3) == 3)
        ambient += item.tint * (0.6 + 2.0 * pow(1.0 - nv, 2.0));
    if (item.kind >> 16 != 0 && v.local.y > float(item.kind >> 16) * 0.01 - 0.22)
        ambient += float3(0.3, 0.17, 0.06);

    return float4(squeeze(clamp(direct * light + ambient, 0.0, 200.0)), 1.0);
}
