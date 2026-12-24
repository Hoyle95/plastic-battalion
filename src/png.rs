const TABLE: [[u32; 256]; 8] = {
    let mut table = [[0; 256]; 8];
    let mut n = 0;
    while n < 256 {
        let (mut c, mut bit) = (n as u32, 0);
        while bit < 8 {
            c = c >> 1 ^ (0xEDB8_8320 & (c & 1).wrapping_neg());
            bit += 1;
        }
        table[0][n] = c;
        n += 1;
    }
    let mut k = 256;
    while k < 2048 {
        let before = table[k / 256 - 1][k % 256];
        table[k / 256][k % 256] = before >> 8 ^ table[0][(before & 255) as usize];
        k += 1;
    }
    table
};

fn crc(data: &[u8], mut crc: u32) -> u32 {
    let (eights, rest) = data.as_chunks::<8>();
    for e in eights {
        let e = (u64::from_le_bytes(*e) ^ crc as u64).to_le_bytes();
        crc = (0..8).fold(0, |c, k| c ^ TABLE[7 - k][e[k] as usize]);
    }
    rest.iter().fold(crc, |c, b| c >> 8 ^ TABLE[0][(c as u8 ^ b) as usize])
}

fn adler(data: &[u8]) -> u32 {
    let (mut a, mut b) = (1u32, 0u32);
    for part in data.chunks(5552) {
        for v in part {
            a += *v as u32;
            b += a;
        }
        (a, b) = (a % 65521, b % 65521);
    }
    b << 16 | a
}

fn chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
    out.extend((data.len() as u32).to_be_bytes());
    out.extend(kind);
    out.extend(data);
    out.extend((!crc(data, crc(kind, !0))).to_be_bytes());
}

pub fn save(path: &str, width: u32, height: u32, bgra: &[u8]) -> std::io::Result<()> {
    let mut rows = Vec::with_capacity(((width * 3 + 1) * height) as usize);
    for row in bgra.chunks_exact(width as usize * 4) {
        rows.push(0);
        rows.extend(row.chunks_exact(4).flat_map(|p| [p[2], p[1], p[0]]));
    }
    let mut packed = vec![0x78, 0x01];
    let blocks = rows.chunks(65535);
    let last = blocks.len() - 1;
    for (i, block) in blocks.enumerate() {
        let len = block.len() as u16;
        packed.push((i == last) as u8);
        packed.extend(len.to_le_bytes());
        packed.extend((!len).to_le_bytes());
        packed.extend(block);
    }
    packed.extend(adler(&rows).to_be_bytes());
    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    let mut header = [width.to_be_bytes(), height.to_be_bytes()].concat();
    header.extend([8, 2, 0, 0, 0]);
    chunk(&mut out, b"IHDR", &header);
    chunk(&mut out, b"IDAT", &packed);
    chunk(&mut out, b"IEND", &[]);
    std::fs::write(path, out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sums_are_right() {
        assert_eq!((!crc(b"123456789", !0), adler(b"Wikipedia")), (0xCBF4_3926, 0x11E6_0398));
        let data: Vec<u8> = (0..100_003u32).map(|n| (n.wrapping_mul(n) >> 7) as u8 | 0xF0).collect();
        let slow = data.iter().fold((1u32, 0u32), |(a, b), v| {
            let a = (a + *v as u32) % 65521;
            (a, (b + a) % 65521)
        });
        assert_eq!(adler(&data), slow.1 << 16 | slow.0);
        assert_eq!(crc(&data, !0), data.iter().fold(!0, |c, b| crc(&[*b], c)));
    }
}
