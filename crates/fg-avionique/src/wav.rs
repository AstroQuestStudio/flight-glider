//! Écriture de fichiers WAV (PCM 16 bits, mono) : de quoi **écouter** les sons générés (variomètre, câble) hors du
//! simulateur. Aucune dépendance ; une valeur non finie ou hors [−1, 1] est bornée (jamais de bruit numérique).

/// Octets d'un fichier WAV PCM 16 bits mono à `sample_rate` Hz.
pub fn wav_bytes(samples: &[f32], sample_rate: u32) -> Vec<u8> {
    let data_len = (samples.len() * 2) as u32;
    let mut out = Vec::with_capacity(44 + samples.len() * 2);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data_len).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes()); // taille du bloc fmt
    out.extend_from_slice(&1u16.to_le_bytes()); // PCM
    out.extend_from_slice(&1u16.to_le_bytes()); // mono
    out.extend_from_slice(&sample_rate.to_le_bytes());
    out.extend_from_slice(&(sample_rate * 2).to_le_bytes()); // octets par seconde
    out.extend_from_slice(&2u16.to_le_bytes()); // octets par échantillon
    out.extend_from_slice(&16u16.to_le_bytes()); // bits
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len.to_le_bytes());
    for &s in samples {
        let v = if s.is_finite() {
            s.clamp(-1.0, 1.0)
        } else {
            0.0
        };
        out.extend_from_slice(&((v * f32::from(i16::MAX)).round() as i16).to_le_bytes());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn l_en_tete_wav_est_exact() {
        let b = wav_bytes(&[0.0, 0.5, -0.5, 1.0], 44_100);
        assert_eq!(&b[0..4], b"RIFF");
        assert_eq!(&b[8..16], b"WAVEfmt ");
        assert_eq!(b.len(), 44 + 8);
        assert_eq!(u32::from_le_bytes(b[4..8].try_into().unwrap()), 36 + 8);
        assert_eq!(u32::from_le_bytes(b[24..28].try_into().unwrap()), 44_100);
        assert_eq!(u32::from_le_bytes(b[28..32].try_into().unwrap()), 88_200);
        assert_eq!(&b[36..40], b"data");
        assert_eq!(u32::from_le_bytes(b[40..44].try_into().unwrap()), 8);
    }

    #[test]
    fn les_echantillons_sont_quantifies_et_les_valeurs_folles_bornees() {
        let b = wav_bytes(&[0.5, -2.0, f32::NAN, f32::INFINITY, 2.0], 8_000);
        let s: Vec<i16> = b[44..]
            .as_chunks::<2>()
            .0
            .iter()
            .map(|c| i16::from_le_bytes(*c))
            .collect();
        assert_eq!(s, vec![16384, -32767, 0, 0, 32767]);
    }

    #[test]
    fn un_son_vide_donne_un_fichier_valide() {
        assert_eq!(wav_bytes(&[], 44_100).len(), 44);
    }
}
