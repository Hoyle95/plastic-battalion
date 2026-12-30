#include "common.slang"

static const uint FIGURES = 106;
static const uint SPARE = 55;
static const uint RADIO = 68;
static const uint MEDIC = 92;
static const uint PLANE = 80;
static const uint TOYS = 82;
static const uint DINO = 87;
static const uint TRUCK = 7;
static const uint CAR = 64;
static const uint SHARD = 32;
static const uint HOSE = 40;
static const uint POOL = 43;
static const uint BRICK = 50;
static const uint TOWER = 60;
static const uint LEVELS = 4;
static const uint BUCKET = 16384;
static const uint FALLEN = 15;

float2 snorm2(uint v)
{
    return float2(snorm16(v), snorm16(v >> 16));
}

float4 multiply(float4 a, float4 b)
{
    return float4(a.w * b.xyz + b.w * a.xyz + cross(a.xyz, b.xyz), a.w * b.w - dot(a.xyz, b.xyz));
}

float4 spin(float3 axis, float angle)
{
    return float4(axis * sin(angle * 0.5), cos(angle * 0.5));
}

bool small(uint figure)
{
    return figure < 7 || figure > 8 && figure < 30 || figure >= RADIO && figure < 72;
}

bool building(uint figure)
{
    return figure > SHARD && figure < HOSE || figure >= TOWER && figure < 64 || figure == 73 || figure == 74 || figure == 89 || figure == 90;
}

float thrift(uint figure)
{
    if (!small(figure))
        return 1.0;
    uint quality = push.globals.quality;
    return quality > 1 ? 1.0 : quality > 0 ? 0.6 : 0.36;
}

void sort(uint slot, uint figure, float3 middle, float radius)
{
    Globals* g = push.globals;
    Draw* draws = (Draw*)push.list;
    uint* lists = (uint*)(push.list + 4096);
    float3 to = middle - g.eye;
    float along = dot(to, g.forward);
    float3 right = normalize(g.right);
    float3 up = normalize(g.up);
    bool seen = along > -radius
        && abs(dot(to, right)) < along * g.side_slope + radius * sqrt(1.0 + g.side_slope * g.side_slope)
        && abs(dot(to, up)) < along * g.up_slope + radius * sqrt(1.0 + g.up_slope * g.up_slope);
    float size = g.resolution.y / (max(length(to), 1.0) * g.up_slope);
    bool house = building(figure);
    if (house)
        size *= 2.6;
    else if (figure == POOL || figure >= BRICK && figure < TOWER || figure >= TOYS && figure < DINO)
        size *= radius * 0.5;
    else if (figure == DINO || figure == DINO + 1)
        size *= 2.6;
    else if (figure >= HOSE && figure < TOWER)
        size *= 0.5;
    size *= thrift(figure);
    uint level = size > 85.0 ? 0 : size > 30.0 ? 1 : size > 11.0 ? 2 : 3;
    if (seen)
    {
        uint bucket = figure * LEVELS + level;
        uint spot;
        InterlockedAdd(draws[bucket].instance_count, 1, spot);
        lists[bucket * BUCKET + spot] = slot;
    }
    float4 s = mul(g.sun_projection, float4(middle, 1.0));
    float margin = 1.0 + radius / g.shadow_reach;
    if (abs(s.x) < margin && abs(s.y) < margin)
    {
        float fine = radius / g.sun_texel;
        if (house)
            fine *= 0.5;
        if (small(figure))
            fine *= min(thrift(figure), 0.6);
        uint bucket = (figure + FIGURES) * LEVELS + (fine > 160.0 ? 0 : fine > 60.0 ? 1 : fine > 20.0 ? 2 : 3);
        uint spot;
        InterlockedAdd(draws[bucket].instance_count, 1, spot);
        lists[bucket * BUCKET + spot] = slot;
    }
}

uint slot_of(uint id)
{
    return push.globals.prop_count + BUCKET + id;
}

void piece(uint id)
{
    if (id >= push.target)
        return;
    Instance item = ((Instance*)push.vertices)[id];
    if (item.scale <= 0.0)
        return;
    uint figure = item.kind & 255;
    bool gear = figure >= 64 && figure != 73 && figure != 74 && figure < TOYS || figure >= 91;
    if (gear)
    {
        item.kind = (item.kind >> 8 & 3) | 8;
        push.instances[slot_of(id)] = item;
        sort(slot_of(id), figure, item.position, figure == PLANE ? 17.0 : figure == 81 ? 13.0 : 5.0);
        return;
    }
    item.kind = (item.kind >> 8 & 3) | (figure > SHARD ? item.kind & 0xfffffc00 : 0) | (figure > SHARD ? 24 : 8);
    uint slot = slot_of(id);
    if (figure == HOSE)
    {
        bool last = (item.kind & 0x400) != 0;
        item.kind = 24 | (last ? LAST : PIPE) | ((item.kind & 0x800) != 0 ? FIRST : 0);
        push.instances[slot] = item;
        if (!last)
            sort(slot, figure, item.position, 1.8);
        return;
    }
    push.instances[slot] = item;
    if (figure == DINO || figure == DINO + 1)
        sort(slot, figure, item.position + float3(0, 7, 0), 14.0);
    else if (figure >= HOSE && figure < TOWER || figure >= TOYS && figure < DINO)
        sort(slot, figure, item.position, figure == POOL ? item.scale * 1.2 : figure >= BRICK ? item.scale * 2.1 : 1.8);
    else if (figure > SHARD)
        sort(slot, figure, item.position + float3(0, 5, 0), 12.0);
    else
        sort(slot, figure, item.position + rotate(item.rotation, float3(0, 3, 0)), 3.4);
}

static const uint HEAD = 13;
static const uint ROWS = 10;
static const uint STEPS = 24;
static const uint IDLES = 3;
static const float ACT = 68.0;

struct Pose
{
    float4 row[ROWS];
};

Pose blend(Pose a, Pose b, float t)
{
    Pose o;
    for (uint i = 0; i < ROWS; i++)
    {
        bool turn = i < 3 || i == 4 || i == 6;
        float4 to = turn && dot(a.row[i], b.row[i]) < 0.0 ? -b.row[i] : b.row[i];
        o.row[i] = lerp(a.row[i], to, t);
        if (turn)
            o.row[i] = normalize(o.row[i]);
    }
    return o;
}

Pose fetch(uint at)
{
    Pose o;
    for (uint i = 0; i < ROWS; i++)
        o.row[i] = push.globals.poses[at + i];
    return o;
}

Pose film(uint at, float t)
{
    float x = saturate(t) * float(STEPS - 1);
    uint i = min(uint(x), STEPS - 2);
    return blend(fetch(at + i * ROWS), fetch(at + i * ROWS + ROWS), x - float(i));
}

float4 undo(float4 q)
{
    return float4(-q.xyz, q.w);
}

float4 facing(float3 forward, float3 up)
{
    float3 z = normalize(forward);
    float3 x = normalize(cross(up, z));
    float3 y = cross(z, x);
    float trace = x.x + y.y + z.z;
    float4 q;
    if (trace > 0.0)
        q = float4(y.z - z.y, z.x - x.z, x.y - y.x, 1.0 + trace);
    else if (x.x > y.y && x.x > z.z)
        q = float4(1.0 + x.x - y.y - z.z, x.y + y.x, z.x + x.z, y.z - z.y);
    else if (y.y > z.z)
        q = float4(x.y + y.x, 1.0 + y.y - x.x - z.z, y.z + z.y, z.x - x.z);
    else
        q = float4(z.x + x.z, y.z + z.y, 1.0 + z.z - x.x - y.y, x.y - y.x);
    return normalize(q);
}

Bone about(float4 turn, float3 from, float3 to)
{
    Bone b;
    b.turn = turn;
    b.shift = to - rotate(turn, from);
    b.size = 1.0;
    return b;
}

float3 apply(Bone b, float3 p)
{
    return rotate(b.turn, p) * b.size + b.shift;
}

static const uint2 RIGS = uint2(7, 8);

void joint(uint id, uint figure, Unit u, float t, float gait, float kick)
{
    Globals* g = push.globals;
    uint own_rig = figure == RADIO ? RIGS.x : figure == MEDIC ? RIGS.y : figure;
    uint rig = uint(g.poses[own_rig / 4][own_rig & 3]);
    float4* head = g.poses + rig;
    uint keys = rig + HEAD;
    Pose pose = fetch(keys);
    float ready = lerp(float(u.mood & 255), float(u.mood >> 8 & 255), t) / 255.0;
    float2 act = float2(float(u.mood >> 16 & 255), float(u.mood >> 24));
    ready = ready * ready * (3.0 - 2.0 * ready);
    if (ready < 1.0)
    {
        float beats = 5.0 + floor(3.0 * hash(float2(id, 11.0)));
        float span = 60.0 / beats;
        float beat = g.time / span + hash(float2(id, 5.0));
        float turn = hash(float2(float(id), fmod(floor(beat), beats)));
        float along = frac(beat) * span / 4.2;
        if (turn < 0.62 && along < 1.0)
        {
            uint which = min(uint(turn / 0.62 * float(IDLES)), IDLES - 1);
            pose = blend(pose, film(keys + (3 + which * STEPS) * ROWS, along), 1.0 - 0.75 * gait);
        }
        float breath = sin(g.time * 1.67552 + float(id)) * 0.012;
        pose.row[3].y += breath;
    }
    if (ready > 0.0)
    {
        Pose aim = fetch(keys + ROWS);
        if (act.y > 0.0 && head[0].w > 6.5)
        {
            float from = act.x > act.y ? act.y : act.x;
            aim = film(keys + (3 + IDLES * STEPS) * ROWS, lerp(from, act.y, t) / ACT);
        }
        else
            aim.row[3].z -= kick * 0.16;
        pose = blend(pose, aim, ready);
    }
    if ((u.lift >> 31) != 0)
        pose = fetch(keys + 2 * ROWS);

    Bone* bones = g.bones;
    uint own = id * BONES;
    float3 waist = head[0].xyz;
    float3 neck = head[1].xyz;
    float3 grip = head[2].xyz;
    Bone root = about(float4(0, 0, 0, 1), 0.0, 0.0);
    Bone torso = about(pose.row[0], waist, waist + float3(pose.row[5].w, pose.row[7].w, pose.row[8].w));
    bones[own] = root;
    bones[own + 1] = torso;
    bones[own + 2] = about(multiply(torso.turn, pose.row[1]), neck, apply(torso, neck));
    float4 turn = multiply(torso.turn, pose.row[2]);
    float3 at = apply(torso, waist + pose.row[3].xyz);
    Bone gun;
    gun.turn = turn;
    gun.size = pose.row[3].w;
    gun.shift = at - rotate(turn, grip) * gun.size;
    bones[own + 9] = gun;
    for (uint i = 0; i < 2; i++)
    {
        float4 hold = pose.row[4 + i * 2];
        Bone hand;
        hand.turn = multiply(turn, hold);
        hand.size = 1.0;
        hand.shift = at + rotate(turn, pose.row[5 + i * 2].xyz - rotate(hold, grip));
        float4* arm = head + 3 + i * 5;
        float3 from = apply(torso, arm[0].xyz);
        float3 wrist = apply(hand, arm[1].xyz);
        float upper = length(arm[2].xyz - arm[0].xyz);
        float lower = 0.68;
        float3 way = wrist - from;
        float far = clamp(length(way), 0.1, upper + lower - 0.002);
        way = normalize(way);
        float3 pole = rotate(torso.turn, pose.row[8 + i].xyz);
        float3 aside = normalize(pole - way * dot(pole, way));
        float near = (far * far + upper * upper - lower * lower) / (2.0 * far);
        float3 elbow = from + way * near + aside * sqrt(max(upper * upper - near * near, 0.0));
        float3 plane = cross(elbow - from, wrist - elbow);
        bones[own + 3 + i * 3] = about(multiply(facing(elbow - from, plane), arm[3]), arm[0].xyz, from);
        bones[own + 4 + i * 3] = about(multiply(facing(wrist - elbow, plane), arm[4]), arm[2].xyz, elbow);
        bones[own + 5 + i * 3] = hand;
    }
}

void drive(uint id, uint figure, float2 at, float2 facing)
{
    Bone* bones = push.globals.bones;
    uint own = id * BONES;
    Bone last = bones[own];
    uint make = figure > 8 ? figure - 62 : figure - TRUCK;
    float half_way = make == 0 ? 1.05 : make == 1 ? 1.72 : make == 2 ? 1.52 : 1.12;
    float yaw = atan2(facing.x, facing.y);
    float2 moved = at - last.turn.zw;
    float swing = yaw - last.shift.y;
    swing -= round(swing / (2.0 * PI)) * 2.0 * PI;
    bool known = last.size == float(make) && last.shift.x == 1.0 && dot(moved, moved) < 9.0 && abs(swing) < 1.0;
    float2 far = 0.0;
    if (known)
        far = last.turn.xy + dot(moved, facing) + float2(-swing, swing) * half_way;
    float circle = make == 1 ? 4096.0 : 2.0 * PI * (make == 0 ? 0.62 : make == 2 ? 0.84 : 0.66);
    Bone next;
    next.turn = float4(far - floor(far / circle) * circle, at);
    next.shift = float3(1.0, yaw, 0.0);
    next.size = float(make);
    bones[own] = next;
}

float height(uint lift)
{
    return (lift >= 20480 ? float(lift) - 32767.0 : float(lift)) / 1024.0;
}

[shader("compute")]
[numthreads(64, 1, 1)]
void main(uint id : SV_DispatchThreadID)
{
    Globals* g = push.globals;
    if (push.source != 0)
    {
        piece(id);
        return;
    }
    if (id >= g.unit_count)
        return;
    Unit u = ((Unit*)push.vertices)[id];
    uint slot = g.prop_count + id;
    uint figure = u.info >> 24 & 15;
    if (figure == FALLEN)
    {
        push.instances[slot].kind = 0;
        return;
    }
    if (figure > 8)
        figure = figure == 14 ? MEDIC : figure + SPARE;
    float t = g.tick_blend;
    float2 at = lerp(u.from, u.to, t);
    float2 facing = normalize(lerp(snorm2(u.facing_from), snorm2(u.facing_to), t) + 1e-5);
    float stride = lerp(float(u.stride & 0xffff), float(u.stride >> 16), t) / 2048.0;
    float gait = lerp(float(u.info & 255), float(u.info >> 8 & 255), t) / 255.0;
    uint army = u.info >> 16 & 127;
    float kick = (u.lift >> 31) != 0 ? 0.0 : max(float(u.info >> 28) - t, 0.0) / 7.0;

    float swing = sin(stride * 2.0 * PI);
    float hop = abs(swing);
    bool truck = figure >= TRUCK && figure != RADIO;
    if (truck)
    {
        hop = 0.0;
        kick *= 0.4;
        swing = sin(stride * 14.0 * PI + float(id)) * 0.08;
    }
    float lean = swing * 0.17 * gait;
    float3 position = float3(at.x, hop * 0.3 * gait + abs(sin(lean)) * 0.9 + lerp(height(u.lift & 0x7fff), height(u.lift >> 16 & 0x7fff), t), at.y);
    float4 turn = spin(float3(0, 1, 0), atan2(facing.x, facing.y) + (truck ? 0.0 : cos(stride * 2.0 * PI) * 0.1 * gait));
    if (truck && (u.lift >> 15 & 1) != 0)
    {
        float beat = floor(fmod(g.time, 256.0) * 15.0);
        float jerk = hash(float2(float(id), beat));
        float left = 1.0 - frac(fmod(g.time, 256.0) * 15.0);
        float push = jerk > 0.4 ? left * (jerk - 0.3) : 0.0;
        float2 way = float2(hash(float2(beat, 3.0)), hash(float2(beat, 7.0))) * 2.0 - 1.0;
        lean += way.x * push * 0.07;
        position.y += push * 0.12;
        position.xz += way * push * 0.12;
    }
    kick *= kick;
    position.xz -= facing * (kick * 0.35);
    float4 rock = multiply(spin(float3(0, 0, 1), lean), spin(float3(1, 0, 0), (truck ? 0.0 : 0.05 * gait) - 0.2 * kick));
    Instance item;
    item.position = position;
    item.scale = 1.0;
    item.rotation = multiply(turn, rock);
    float shade = 0.92 + 0.16 * hash(float2(id, 3.0));
    item.tint = g.tints[army & 3].rgb * shade;
    item.kind = (u.info >> 23 & 1) * 2 | (truck ? 12 : 8 | POSED);
    if (figure == TRUCK || figure == TRUCK + 1 || figure == CAR || figure == CAR + 1)
    {
        drive(id, figure, at, facing);
        item.kind |= ROLLS;
    }
    push.instances[slot] = item;
    if (!truck)
        joint(id, figure, u, t, gait, kick);
    sort(slot, figure, position + float3(0, 2.4, 0), 3.2);
}
