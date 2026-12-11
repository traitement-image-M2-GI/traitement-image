//! Histogramme d'une image (cours 02 « Traitement de base », diapos 2 à 5).
//!
//! H(k) = nombre de pixels de l'image ayant la valeur k, pour k de 0 à 255.
//! P(k) = H(k) / Nbp                  histogramme normalisé : proportion de pixels de valeur k (Σ P = 1)
//! C(k) = P(0) + P(1) + … + P(k)      histogramme cumulé : proportion de pixels ≤ k (C(255) = 1)
//! Pour une image couleur : un histogramme par canal (R, G, B).
//!
//! Statistiques calculées depuis l'histogramme (diapos 3 à 5) :
//!   luminance μ = Σ k × P(k)     contraste σ = √( Σ (k − μ)² × P(k) )     dynamique [min, max]
//!   médiane = premier k tel que C(k) ≥ 0,5
//!
//! Sortie : un fichier JSON (format décrit dans DEVELOPPEMENT.md) avec
//!   - "courbes" : une courbe par canal (256 valeurs) : H(k) ou P(k) en barres, C(k) en ligne
//!   - "valeurs" : luminance (moyenne), contraste (écart-type), dynamique (min, max), médiane

use crate::pnm::{self, Image};
use crate::{verifier_arguments, Resultat};
use std::fs;

/// Calcule l'histogramme du canal `canal` (0 en gris ; 0, 1, 2 = R, G, B en couleur).
pub fn calculer(image: &Image, canal: usize) -> [u64; 256] {
    let mut h = [0u64; 256];
    // Les valeurs du canal `canal` sont aux indices canal, canal + canaux, canal + 2 × canaux…
    for &v in image.pixels.iter().skip(canal).step_by(image.canaux) {
        h[v as usize] += 1;
    }
    h
}

/// Statistiques d'un canal, calculées à partir de son histogramme.
pub struct Statistiques {
    pub moyenne: f64,    // luminance (diapo 4)
    pub ecart_type: f64, // contraste (diapo 5)
    pub min: u8,         // dynamique [min, max] (diapo 3)
    pub max: u8,
    pub mediane: u8,     // premier k tel que C(k) ≥ 0,5
}

pub fn statistiques(h: &[u64; 256]) -> Statistiques {
    let n: u64 = h.iter().sum();
    let n_f = n as f64;
    let moyenne = h.iter().enumerate().map(|(k, &c)| k as f64 * c as f64).sum::<f64>() / n_f;
    let variance = h.iter().enumerate().map(|(k, &c)| c as f64 * (k as f64 - moyenne).powi(2)).sum::<f64>() / n_f;
    // premier et dernier niveau présent (l'image a au moins un pixel)
    let min = h.iter().position(|&c| c > 0).unwrap_or(0) as u8;
    let max = h.iter().rposition(|&c| c > 0).unwrap_or(0) as u8;
    // C(k) ≥ 0,5  <=>  cumul(k) / n ≥ 1/2  <=>  2 × cumul(k) ≥ n (en entiers, sans arrondi)
    let mut cumul = 0u64;
    let mediane = h
        .iter()
        .position(|&c| {
            cumul += c;
            2 * cumul >= n
        })
        .unwrap_or(0) as u8;
    Statistiques { moyenne, ecart_type: variance.sqrt(), min, max, mediane }
}

/// Ce que trace la courbe.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Type {
    /// H(k) : nombre de pixels
    Nombre,
    /// P(k) = H(k) / Nbp
    Normalise,
    /// C(k) = P(0) + … + P(k)
    Cumule,
}

/// P(k) = H(k) / Nbp
pub fn normalise(h: &[u64; 256]) -> [f64; 256] {
    let n = h.iter().sum::<u64>() as f64;
    h.map(|c| c as f64 / n)
}

/// C(k) = P(0) + … + P(k), calculé comme cumul(k) / Nbp : C(255) vaut exactement 1.
pub fn cumule(h: &[u64; 256]) -> [f64; 256] {
    let n = h.iter().sum::<u64>() as f64;
    let mut cumul = 0u64;
    h.map(|c| {
        cumul += c;
        cumul as f64 / n
    })
}

/// `traitements histogramme <entrée> <sortie.json> <nombre H(k)|normalisé P(k)|cumulé C(k)>`
pub fn executer(args: &[String]) -> Resultat {
    verifier_arguments(args, &["entrée", "sortie.json", "type (nombre H(k)|normalisé P(k)|cumulé C(k))"])?;
    let image = pnm::lire(&args[0])?;
    let type_ = match args[2].as_str() {
        "nombre H(k)" => Type::Nombre,
        "normalisé P(k)" => Type::Normalise,
        "cumulé C(k)" => Type::Cumule,
        autre => return Err(format!("type inconnu : « {autre} » (nombre H(k), normalisé P(k) ou cumulé C(k))").into()),
    };
    fs::write(&args[1], vers_json(&image, type_))?;
    Ok(())
}

/// Construit le JSON de sortie (écrit à la main : pas de bibliothèque externe).
fn vers_json(image: &Image, type_: Type) -> String {
    let canaux: &[(&str, &str, &str)] = if image.est_couleur() {
        &[("Rouge", "R", "#e34948"), ("Vert", "G", "#008300"), ("Bleu", "B", "#2a78d6")]
    } else {
        &[("Niveaux de gris", "", "")]
    };

    let mut courbes = Vec::new();
    let mut valeurs = Vec::new();
    for (c, (nom, court, couleur)) in canaux.iter().enumerate() {
        let h = calculer(image, c);
        let (liste, style) = match type_ {
            Type::Nombre => (h.iter().map(|v| v.to_string()).collect::<Vec<_>>(), "barres"),
            Type::Normalise => (normalise(&h).iter().map(|v| v.to_string()).collect(), "barres"),
            Type::Cumule => (cumule(&h).iter().map(|v| v.to_string()).collect(), "ligne"),
        };
        let liste = liste.join(",");
        let couleur = if couleur.is_empty() { String::new() } else { format!(", \"couleur\": \"{couleur}\"") };
        courbes.push(format!("{{\"nom\": \"{nom}\", \"style\": \"{style}\"{couleur}, \"valeurs\": [{liste}]}}"));

        let s = statistiques(&h);
        let suffixe = if court.is_empty() { String::new() } else { format!(" ({court})") };
        valeurs.push(format!("\"moyenne{suffixe}\": {:.2}", s.moyenne));
        valeurs.push(format!("\"écart-type{suffixe}\": {:.2}", s.ecart_type));
        valeurs.push(format!("\"min{suffixe}\": {}", s.min));
        valeurs.push(format!("\"max{suffixe}\": {}", s.max));
        valeurs.push(format!("\"médiane{suffixe}\": {}", s.mediane));
    }
    valeurs.push(format!("\"pixels\": {}", image.nb_pixels()));

    format!("{{\n\"courbes\": [{}],\n\"valeurs\": {{{}}}\n}}\n", courbes.join(",\n"), valeurs.join(", "))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compte_chaque_niveau() {
        let image = Image::depuis_pixels(4, 2, 1, vec![100, 100, 100, 101, 101, 102, 103, 103]).unwrap();
        let h = calculer(&image, 0);
        assert_eq!((h[100], h[101], h[102], h[103]), (3, 2, 1, 2));
        assert_eq!(h.iter().sum::<u64>(), 8); // chaque pixel compté une fois
    }

    #[test]
    fn un_histogramme_par_canal_en_couleur() {
        // 2 pixels : (255, 0, 10) et (255, 0, 20)
        let image = Image::depuis_pixels(2, 1, 3, vec![255, 0, 10, 255, 0, 20]).unwrap();
        assert_eq!(calculer(&image, 0)[255], 2); // R
        assert_eq!(calculer(&image, 1)[0], 2); // G
        assert_eq!((calculer(&image, 2)[10], calculer(&image, 2)[20]), (1, 1)); // B
    }

    #[test]
    fn statistiques_simples() {
        let image = Image::depuis_pixels(4, 1, 1, vec![0, 0, 255, 255]).unwrap();
        let s = statistiques(&calculer(&image, 0));
        assert_eq!((s.min, s.max), (0, 255));
        assert!((s.moyenne - 127.5).abs() < 1e-9);
        assert!((s.ecart_type - 127.5).abs() < 1e-9);
    }

    #[test]
    fn json_contient_courbes_et_valeurs() {
        let image = Image::depuis_pixels(2, 1, 1, vec![10, 20]).unwrap();
        let json = vers_json(&image, Type::Nombre);
        assert!(json.contains("\"courbes\"") && json.contains("\"valeurs\""));
        assert!(json.contains("\"moyenne\": 15.00"));
    }

    /// L'exemple expliqué : 8 pixels 100 100 100 101 101 102 103 103
    fn exemple() -> [u64; 256] {
        let image = Image::depuis_pixels(4, 2, 1, vec![100, 100, 100, 101, 101, 102, 103, 103]).unwrap();
        calculer(&image, 0)
    }

    #[test]
    fn normalise_exemple() {
        let p = normalise(&exemple());
        assert_eq!((p[100], p[101], p[102], p[103]), (0.375, 0.25, 0.125, 0.25));
        assert_eq!(p[99], 0.0);
        assert!((p.iter().sum::<f64>() - 1.0).abs() < 1e-12); // Σ P(k) = 1
    }

    #[test]
    fn cumule_exemple() {
        let c = cumule(&exemple());
        assert_eq!((c[99], c[100], c[101], c[102], c[103], c[255]), (0.0, 0.375, 0.625, 0.75, 1.0, 1.0));
        // C(k) × 255 arrondi = LUT de l'égalisation (96, 159, 191, 255)
        let lut: Vec<u8> = (100..=103).map(|k| (c[k] * 255.0).round() as u8).collect();
        assert_eq!(lut, vec![96, 159, 191, 255]);
    }

    #[test]
    fn statistiques_exemple() {
        let s = statistiques(&exemple());
        assert!((s.moyenne - 101.25).abs() < 1e-9);
        assert!((s.ecart_type - 1.4375f64.sqrt()).abs() < 1e-9);
        assert_eq!((s.min, s.max, s.mediane), (100, 103, 101));
    }

    #[test]
    fn mediane_pile_a_la_moitie() {
        // 0 0 255 255 : C(0) = 0,5 -> médiane 0 (premier k tel que C(k) ≥ 0,5)
        let image = Image::depuis_pixels(4, 1, 1, vec![0, 0, 255, 255]).unwrap();
        assert_eq!(statistiques(&calculer(&image, 0)).mediane, 0);
    }

    #[test]
    fn json_selon_le_type() {
        let image = Image::depuis_pixels(2, 1, 1, vec![10, 20]).unwrap();
        let cumule = vers_json(&image, Type::Cumule);
        assert!(cumule.contains("\"style\": \"ligne\"") && cumule.contains("0.5,0.5"));
        let normalise = vers_json(&image, Type::Normalise);
        assert!(normalise.contains("\"style\": \"barres\"") && normalise.contains("\"médiane\": 10"));
    }
}
