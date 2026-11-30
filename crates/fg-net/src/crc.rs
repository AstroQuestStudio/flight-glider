//! CRC-32 (IEEE 802.3). Copie de `fg_zone::tile::crc32` (aussi utilisée par le fichier de rejeu), recopiée ici pour que
//! le crate reste autonome. Le test de la valeur de contrôle garantit la même fonction.

/// Table du CRC-32 (polynôme réfléchi 0xEDB88320), calculée à la compilation.
const CRC_TABLE: [u32; 256] = {
    let mut table = [0u32; 256];
    let mut n = 0;
    while n < 256 {
        let mut crc = n as u32;
        let mut k = 0;
        while k < 8 {
            crc = if crc & 1 != 0 {
                (crc >> 1) ^ 0xEDB8_8320
            } else {
                crc >> 1
            };
            k += 1;
        }
        table[n] = crc;
        n += 1;
    }
    table
};

/// CRC-32 (IEEE 802.3), par table. Valeur de contrôle : « 123456789 » → 0xCBF43926.
pub fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &b in data {
        crc = (crc >> 8) ^ CRC_TABLE[((crc ^ u32::from(b)) & 0xFF) as usize];
    }
    !crc
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn valeur_de_controle() {
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
        assert_eq!(crc32(b""), 0);
    }
}
